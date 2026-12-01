//! The `cooling_study` tool: the Simulation tab's *Cooling* study of the open part or
//! assembly, a flow around the model that carries its heat away while the bodies conduct it
//! (conjugate heat transfer), run through OpenFOAM by `oxyde_flow` as the tab runs it.
//!
//! The model is gathered as for [`super::thermal_study`]: every solid tessellated, placed and
//! labelled face by face. Each solid becomes a body of the study with its material's
//! conductivity; the loads are the thermal ones, on faces picked by selectors. The fluid is
//! around the model (an external flow), moved by a free stream, by gravity (natural
//! convection), or both.
//!
//! What comes back is read as numbers: the mesh and how the run went, every body's
//! temperatures, the heat that crosses into the fluid against the heat put in, and for each
//! set of faces asked for in `report` the heat they give the fluid and the **film** that
//! amounts to, W/(m²·K): the heat over the wetted area times the faces' mean temperature
//! above the fluid's coming in. That film is what a `thermal_study`'s convection load takes.
//!
//! OpenFOAM is a separate program: the case is a folder, kept after the run, which ParaView
//! opens. With `"save": true` the study is also written into the model's `.oxysim` as a
//! cooling study, where the Simulation tab finds it.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use oxyde_flow::log::LogState;
use oxyde_flow::plot::{self, Quantity};
use oxyde_flow::{
    Case, Domain, FlowResults, FlowStudy, FlowType, Fluid, Heat, HeatLoad, HeatLoadKind,
    Installation, MeshSettings as FlowMesh, PolyMesh, Progress, RunError, RunReport, Solid,
    SolverSettings, Stage, Surface, Turbulence,
};
use oxyde_format::simulation::{
    CoolingSettings, FlowAnalysis, FlowGoal, FlowGoalKind, FlowSettings, FlowTurbulence,
    Fluid as FileFluid,
};

use super::*;

/// The most cells a mesh may be asked for: about 16 GB of OpenFOAM at its peak.
const MOST_CELLS: u64 = 8_000_000;
/// The cells a mesh may have when the study does not say: about 4 GB.
const DEFAULT_CELLS: u64 = 2_000_000;
/// A progress line goes to the standard error at most this often while a program runs.
const PROGRESS_EVERY: Duration = Duration::from_secs(5);
/// The region names `oxyde_flow::cooling` splits the mesh into.
const FLUID_REGION: &str = "fluid";
const SOLID_REGION: &str = "solid";

/// How far a run goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Only {
    /// The case written, nothing run: OpenFOAM is not needed.
    Case,
    /// Meshed and checked, not solved.
    Mesh,
    /// Everything.
    All,
}

/// The study's flow, as asked for.
struct Asked {
    velocity: [f64; 3],
    fluid: Fluid,
    turbulence: Turbulence,
    solver: SolverSettings,
    /// The fluid's thermal side and gravity; no solids or loads yet.
    heat: Heat,
    mesh: FlowMesh,
    /// The mesh level asked for, or the one nearest the cell sizes typed in: what a study
    /// document keeps.
    level: u32,
    /// Whether the cell sizes were typed in.
    explicit_mesh: bool,
    domain: Option<Domain>,
}

pub(crate) fn cooling_study(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let on_assembly = study_target(session, args)?;
    let (out, png) = {
        let Session {
            kernel,
            part,
            assembly,
            ..
        } = &mut *session;
        if on_assembly {
            let doc = assembly
                .as_ref()
                .ok_or("no assembly is open: use new_assembly or open_assembly")?;
            let model = gather_assembly(kernel, doc)?;
            run(&model, Some(doc), args)?
        } else {
            let doc = part
                .as_ref()
                .ok_or("no part is open: use new_part or open_part first")?;
            let model = gather_part(kernel, doc)?;
            run(&model, None, args)?
        }
    };
    let mut output = ToolOutput::json(&out);
    if let Some(png) = png {
        output
            .images
            .push(crate::looking::write_image(session, args, "cooling", png)?);
    }
    Ok(output)
}

// ---- Arguments ------------------------------------------------------------------------------

/// `[x, y, z]`.
fn triple(value: &Value, what: &str) -> Result<[f64; 3]> {
    let p = args::point3(value, what)?;
    Ok([p.x, p.y, p.z])
}

/// A whole number of at least 1, when given.
fn opt_count(item: &Value, key: &str) -> Result<Option<u32>> {
    match args::opt(item, key) {
        None => Ok(None),
        Some(_) => args::count(item, key).map(Some),
    }
}

/// A number above zero, when given.
fn opt_positive(item: &Value, key: &str) -> Result<Option<f64>> {
    match args::opt(item, key) {
        None => Ok(None),
        Some(_) => args::positive(item, key).map(Some),
    }
}

fn parse_only(args: &Value) -> Result<Only> {
    Ok(match args::opt_str(args, "only")? {
        None | Some("all") => Only::All,
        Some("case") => Only::Case,
        Some("mesh") => Only::Mesh,
        Some(other) => {
            return Err(format!(
                "unknown \"only\": \"{other}\" (case: write the OpenFOAM case; mesh: mesh it too)"
            ));
        }
    })
}

/// The smallest box holding the model, mm.
fn bounds_of(model: &Model<'_>) -> Result<([f64; 3], [f64; 3])> {
    let mut points = model.surfaces.iter().flat_map(|s| s.positions.iter());
    let first = *points.next().ok_or("the model has no solid to study")?;
    let (mut min, mut max) = (first, first);
    for p in points {
        for ((lo, hi), &x) in min.iter_mut().zip(max.iter_mut()).zip(p) {
            *lo = lo.min(x);
            *hi = hi.max(x);
        }
    }
    Ok((min, max))
}

fn parse_asked(args: &Value, bounds: ([f64; 3], [f64; 3])) -> Result<Asked> {
    let empty = json!({});
    let flow = args::opt(args, "flow").unwrap_or(&empty);
    if !flow.is_object() {
        return Err(
            "\"flow\" is an object: velocity, fluid, turbulence, iterations, residual, processes"
                .to_owned(),
        );
    }
    match args::opt_str(flow, "analysis")? {
        None | Some("external") => {}
        Some("internal") => {
            return Err(
                "cooling_study solves the flow around the model (\"analysis\": \"external\"); \
                 an internal flow, through lids, is set up in the Simulation tab"
                    .to_owned(),
            );
        }
        Some(other) => return Err(format!("unknown \"analysis\": \"{other}\" (external)")),
    }
    let velocity = match args::opt(flow, "velocity") {
        Some(v) => triple(v, "\"velocity\"")?,
        None => [0.0; 3],
    };
    let mut fluid = Fluid::air();
    if let Some(given) = args::opt(flow, "fluid") {
        if let Some(name) = args::opt_str(given, "name")? {
            fluid.name = name.to_owned();
        }
        fluid.density = args::positive(given, "density")?;
        fluid.viscosity = args::positive(given, "viscosity")?;
    }
    let extents: Vec<f64> = bounds
        .0
        .iter()
        .zip(&bounds.1)
        .map(|(lo, hi)| hi - lo)
        .collect();
    let largest = extents.iter().copied().fold(1e-3, f64::max);
    let turbulence = match args::opt_str(flow, "turbulence")? {
        None | Some("laminar") => Turbulence::Laminar,
        Some("turbulent") => {
            let intensity = opt_positive(flow, "intensity")?.unwrap_or(0.05);
            if intensity > 1.0 {
                return Err("\"intensity\" goes up to 1 (0.05 for 5 %)".to_owned());
            }
            Turbulence::KOmegaSst {
                intensity,
                // Seven hundredths of the model's size, the usual estimate of the eddies'.
                length: opt_positive(flow, "length")?.unwrap_or(0.07 * largest),
            }
        }
        Some(other) => {
            return Err(format!(
                "unknown \"turbulence\": \"{other}\" (laminar or turbulent)"
            ));
        }
    };
    let solver = SolverSettings {
        iterations: opt_count(flow, "iterations")?.unwrap_or(500),
        residual: opt_positive(flow, "residual")?.unwrap_or(1e-4),
        processes: opt_count(flow, "processes")?.unwrap_or(1),
    };
    if solver.iterations > 100_000 {
        return Err("\"iterations\" goes up to 100 000".to_owned());
    }

    let cooling = args::opt(args, "cooling").unwrap_or(&empty);
    if !cooling.is_object() {
        return Err(
            "\"cooling\" is an object: specific_heat, conductivity, expansion, temperature, gravity"
                .to_owned(),
        );
    }
    let mut heat = Heat::air();
    if let Some(value) = opt_positive(cooling, "specific_heat")? {
        heat.specific_heat = value;
    }
    if let Some(value) = opt_positive(cooling, "conductivity")? {
        heat.conductivity = value;
    }
    if let Some(value) = args::opt_f64(cooling, "expansion")? {
        if value < 0.0 {
            return Err("\"expansion\" must not be negative".to_owned());
        }
        heat.expansion = value;
    }
    if args::opt(cooling, "temperature").is_some() {
        heat.temperature = celsius(cooling, "temperature")?;
    }
    heat.gravity = match args::opt(cooling, "gravity") {
        Some(g) => {
            let g = triple(g, "\"gravity\"")?;
            if g.iter().all(|x| *x == 0.0) {
                return Err("\"gravity\" must not be zero: leave it out for none".to_owned());
            }
            Some(g)
        }
        None => None,
    };
    if velocity.iter().all(|v| *v == 0.0) && heat.gravity.is_none() {
        return Err(
            "nothing moves the fluid: give \"flow\": {\"velocity\": [x, y, z]} (m/s), or \
             \"cooling\": {\"gravity\": [0, -9.81, 0]} for natural convection in still air"
                .to_owned(),
        );
    }

    let flow_type = FlowType::External { velocity };
    let turbulent = matches!(turbulence, Turbulence::KOmegaSst { .. });
    let mesh_args = args::opt(args, "mesh").unwrap_or(&empty);
    if !mesh_args.is_object() {
        return Err(
            "\"mesh\" is an object: level, or cell_size with surface_level, feature_level, \
             max_cells"
                .to_owned(),
        );
    }
    let max_cells = match opt_count(mesh_args, "max_cells")? {
        None => DEFAULT_CELLS,
        Some(n) if u64::from(n) <= MOST_CELLS => u64::from(n),
        Some(_) => return Err(format!("\"max_cells\" goes up to {MOST_CELLS}")),
    };
    let asked_level = opt_count(mesh_args, "level")?;
    if let Some(level) = asked_level
        && !oxyde_flow::setup::LEVELS.contains(&level)
    {
        return Err("\"level\" goes from 1 (coarse) to 7 (fine)".to_owned());
    }
    let of_level = |level: u32| {
        oxyde_flow::setup::mesh_for_level(level, bounds, flow_type, turbulent, max_cells)
    };
    let (mesh, level, explicit_mesh) = match (asked_level, args::opt(mesh_args, "cell_size")) {
        (Some(_), Some(_)) => {
            return Err("give the mesh a \"level\" or a \"cell_size\", not both".to_owned());
        }
        (level, None) => {
            let level = level.unwrap_or(oxyde_flow::setup::DEFAULT_LEVEL);
            (of_level(level), level, false)
        }
        (None, Some(_)) => {
            let refinement = |key: &str, default: u32| -> Result<u32> {
                match args::opt_f64(mesh_args, key)? {
                    None => Ok(default),
                    Some(n) if n.fract() == 0.0 && (0.0..=10.0).contains(&n) => Ok(n as u32),
                    Some(_) => Err(format!("\"{key}\" is a whole number from 0 to 10")),
                }
            };
            let surface_level = refinement("surface_level", 1)?;
            let mesh = FlowMesh {
                cell_size: args::positive(mesh_args, "cell_size")?,
                surface_level,
                feature_level: refinement("feature_level", surface_level)?,
                layers: refinement("layers", 0)?,
                max_cells,
            };
            // The level whose finest cells are nearest: what a study document can keep.
            let nearest = oxyde_flow::setup::LEVELS
                .min_by(|a, b| {
                    let off = |l: &u32| (of_level(*l).finest() / mesh.finest()).ln().abs();
                    off(a).total_cmp(&off(b))
                })
                .unwrap_or(oxyde_flow::setup::DEFAULT_LEVEL);
            (mesh, nearest, true)
        }
    };
    let domain = match args::opt(args, "domain") {
        None => None,
        Some(d) => Some(Domain {
            min: triple(args::get(d, "min")?, "the domain's \"min\"")?,
            max: triple(args::get(d, "max")?, "the domain's \"max\"")?,
        }),
    };
    Ok(Asked {
        velocity,
        fluid,
        turbulence,
        solver,
        heat,
        mesh,
        level,
        explicit_mesh,
        domain,
    })
}

/// The loads as the flow takes them. A cooling study has no radiation.
fn heat_loads(loads: &[ParsedLoad]) -> Result<Vec<HeatLoad>> {
    let mut out = Vec::new();
    for load in loads {
        let kind = match load.kind {
            LoadSort::Temperature { celsius } => HeatLoadKind::Temperature { celsius },
            LoadSort::HeatPower { watts } => HeatLoadKind::Power { watts },
            LoadSort::HeatFlux { flux } => HeatLoadKind::Flux { flux },
            LoadSort::Convection {
                coefficient,
                ambient,
            } => HeatLoadKind::Convection {
                coefficient,
                ambient,
            },
            LoadSort::InternalHeat { watts } => HeatLoadKind::Internal { watts },
            LoadSort::Radiation { .. } => {
                return Err(format!(
                    "{}: a cooling study has no radiation (thermal_study has): leave it out, or \
                     add its share as a convection on faces the fluid does not touch",
                    load.name
                ));
            }
        };
        out.push(HeatLoad {
            kind,
            labels: load.labels.clone(),
        });
    }
    if !out
        .iter()
        .any(|l| !matches!(l.kind, HeatLoadKind::Convection { .. }))
    {
        return Err(
            "nothing heats the model: add an internal_heat, a heat_power, a heat_flux or a \
             temperature"
                .to_owned(),
        );
    }
    Ok(out)
}

/// The study as `oxyde_flow` takes it, checked.
fn flow_study(
    model: &Model<'_>,
    asked: &Asked,
    bounds: ([f64; 3], [f64; 3]),
    loads: &[ParsedLoad],
    materials: &[(ThermalMaterial, Source)],
) -> Result<FlowStudy> {
    let surfaces: Vec<Surface> = model
        .surfaces
        .iter()
        .map(|s| Surface {
            positions: s.positions.clone(),
            triangles: s.triangles.clone(),
            labels: s.labels.clone(),
        })
        .collect();
    let solids = model
        .bodies
        .iter()
        .zip(materials)
        .map(|(body, (material, _))| Solid {
            name: body.name.clone(),
            conductivity: material.conductivity,
            // A steady state never uses it; OpenFOAM wants one.
            density: if material.density > 0.0 {
                material.density
            } else {
                1000.0
            },
        })
        .collect();
    let flow_type = FlowType::External {
        velocity: asked.velocity,
    };
    let still = asked.velocity.iter().all(|v| *v == 0.0);
    let domain = match (asked.domain, asked.heat.gravity) {
        (Some(domain), _) => domain,
        // Still surroundings: the domain reaches further above, for the plume.
        (None, Some(g)) if still => Domain::external(bounds, [-g[0], -g[1], -g[2]]),
        (None, _) => oxyde_flow::setup::automatic_domain(bounds, flow_type, asked.mesh.cell_size),
    };
    let study = FlowStudy {
        surfaces,
        flow_type,
        domain,
        fluid: asked.fluid.clone(),
        turbulence: asked.turbulence,
        conditions: Vec::new(),
        goals: Vec::new(),
        mesh: asked.mesh,
        solver: asked.solver,
        heat: Some(Heat {
            solids,
            loads: heat_loads(loads)?,
            ..asked.heat.clone()
        }),
    };
    study.check().map_err(|e| e.to_string())?;
    Ok(study)
}

/// Where the case goes: the folder asked for, else one in the temporary folder named after
/// the study.
fn case_dir(args: &Value, name: &str) -> Result<PathBuf> {
    if let Some(dir) = args::opt_str(args, "case_dir")? {
        let dir = PathBuf::from(dir);
        return Ok(std::path::absolute(&dir).unwrap_or(dir));
    }
    let plain: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    Ok(std::env::temp_dir()
        .join("oxyde-mcp")
        .join(format!("cooling-{plain}")))
}

// ---- The run --------------------------------------------------------------------------------

/// Follows a run: where it is, how long meshing and solving took, and a line on the
/// standard error now and then so a batch run shows it is alive.
struct Watch {
    started: Instant,
    stage: Option<Stage>,
    /// When the mesh was done: the first program after its check started.
    meshed: Option<Instant>,
    last_line: Option<Instant>,
    solver_log: PathBuf,
}

impl Watch {
    fn new(case: &Case) -> Self {
        Self {
            started: Instant::now(),
            stage: None,
            meshed: None,
            last_line: None,
            solver_log: case.dir.join(format!("log.{}", case.solver)),
        }
    }

    /// Whether `stage` comes after the mesh and its check.
    fn past_mesh(stage: Stage) -> bool {
        matches!(
            stage,
            Stage::Decomposing | Stage::Initialising | Stage::Solving | Stage::Reconstructing
        )
    }

    fn see(&mut self, progress: &Progress) {
        let now = Instant::now();
        if self.stage != Some(progress.stage) {
            self.stage = Some(progress.stage);
            if Self::past_mesh(progress.stage) && self.meshed.is_none() {
                self.meshed = Some(now);
            }
            eprintln!(
                "cooling_study: {} ({:.0} s)",
                progress.stage.describe(),
                self.started.elapsed().as_secs_f64()
            );
            self.last_line = Some(now);
            return;
        }
        if progress.stage != Stage::Solving
            || self
                .last_line
                .is_some_and(|last| now.duration_since(last) < PROGRESS_EVERY)
        {
            return;
        }
        self.last_line = Some(now);
        let residuals: Vec<String> = progress
            .residuals
            .iter()
            .map(|(field, r)| format!("{field} {r:.1e}"))
            .collect();
        let hottest = hottest_in_log(&self.solver_log)
            .map_or_else(String::new, |t| format!(", hottest {t:.2} °C"));
        eprintln!(
            "cooling_study: iteration {} of {}{hottest}; {}",
            progress.iteration,
            progress.iterations,
            residuals.join(", ")
        );
    }

    /// Seconds spent meshing and solving, up to now.
    fn seconds(&self) -> (f64, f64) {
        let total = self.started.elapsed().as_secs_f64();
        match self.meshed {
            Some(meshed) => {
                let meshing = meshed.duration_since(self.started).as_secs_f64();
                (meshing, total - meshing)
            }
            None => (total, 0.0),
        }
    }
}

/// The hottest temperature the end of a solver's log names, °C: the highest of its last
/// `Min/max T:` lines (the solid's, where the heat is made).
fn hottest_in_log(log: &Path) -> Option<f64> {
    let mut file = std::fs::File::open(log).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(16_384)))
        .ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    hottest_of(&String::from_utf8_lossy(&tail))
}

/// The highest temperature of the `Min/max T:` lines of the last iteration of `text` that
/// has any (the one still running may have none yet), °C.
fn hottest_of(text: &str) -> Option<f64> {
    let mut hottest: Option<f64> = None;
    for line in text.lines().rev() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Min/max T:") {
            if let Some(t) = rest
                .split_whitespace()
                .nth(1)
                .and_then(|t| t.parse::<f64>().ok())
            {
                hottest = Some(hottest.map_or(t, |h| h.max(t)));
            }
        } else if line.starts_with("Time = ") && hottest.is_some() {
            break;
        }
    }
    hottest.map(|kelvin| kelvin - KELVIN)
}

/// What `checkMesh` said of a case meshed and not solved.
fn mesh_check(case: &Case) -> LogState {
    let mut state = LogState::default();
    if let Ok(text) = std::fs::read_to_string(case.dir.join("log.checkMesh")) {
        for line in text.lines() {
            state.feed(line);
        }
    }
    state.finish();
    state
}

/// Writes the case, runs it as far as `only` says and reads it back.
fn run(
    model: &Model<'_>,
    doc: Option<&AssemblyDoc>,
    args: &Value,
) -> Result<(Value, Option<Vec<u8>>)> {
    let name = args::opt_str(args, "name")?
        .unwrap_or("Cooling 1")
        .trim()
        .to_owned();
    if name.is_empty() {
        return Err("the study needs a name".to_owned());
    }
    let only = parse_only(args)?;
    let save = args::bool(args, "save", false)?;
    if save {
        // Before the work, not after it.
        model_file(model)?;
    }
    let bounds = bounds_of(model)?;
    let asked = parse_asked(args, bounds)?;
    let loads = parse_loads(model, doc, args)?;
    let overrides = overrides(model, doc, args)?;
    let materials = materials(model, &overrides)?;
    let probes = parse_probes(args)?;
    let reports = parse_reports(model, doc, args)?;
    let study = flow_study(model, &asked, bounds, &loads, &materials)?;

    let mut out = json!({
        "study": name,
        "model": if model.assembly { "assembly" } else { "part" },
    });
    out.set("flow", flow_json(&study));
    out.set("materials", materials_json(model, &materials));
    if save {
        // Before the run: a run takes minutes to hours, and the study is the tab's whatever
        // becomes of it.
        let saved = save_study(model, &name, &asked, &loads, &overrides, &reports)?;
        out.set("saved", json!(saved.display().to_string()));
        if asked.explicit_mesh {
            out.set(
                "saved_note",
                json!(format!(
                    "a study document keeps a mesh level, not cell sizes: level {} is the \
                     nearest to these",
                    asked.level
                )),
            );
        }
    }

    let dir = case_dir(args, &name)?;
    let case = oxyde_flow::write_case(&dir, &study)
        .map_err(|e| format!("the OpenFOAM case could not be written: {e}"))?;
    out.set("case", json!(dir.display().to_string()));
    if only == Only::Case {
        out.set("only", json!("case"));
        out.set("mesh", mesh_json(&study, None, None));
        return Ok((out, None));
    }

    let install = Installation::find().map_err(|e| e.to_string())?;
    if study.solver.processes > 1 {
        let launcher = if cfg!(windows) { "mpiexec" } else { "mpirun" };
        install.program(launcher).map_err(|e| {
            format!(
                "\"processes\": {} needs MPI ({launcher}): {e}",
                study.solver.processes
            )
        })?;
    }
    let cancel = AtomicBool::new(false);
    let mut watch = Watch::new(&case);
    let ran = oxyde_flow::run(&case, &install, &cancel, &mut |progress| {
        watch.see(progress);
        // The mesh is made and checked: its numbers are what was asked for.
        if only == Only::Mesh && Watch::past_mesh(progress.stage) {
            cancel.store(true, Ordering::Relaxed);
        }
    });
    let (meshing, solving) = watch.seconds();
    if oxyde_flow::run::edges_not_snapped(&dir) {
        out.set(
            "mesh_note",
            json!(
                "OpenFOAM's snapping to sharp edges failed: the mesh was made again without \
                 it, and rounds the model's edges off by about a cell"
            ),
        );
    }
    let report = match ran {
        Ok(report) => report,
        Err(RunError::Cancelled) if only == Only::Mesh => {
            let check = mesh_check(&case);
            let report = RunReport {
                cells: check.cells,
                mesh_ok: check.mesh_ok,
                failed_checks: check.failed_checks,
                ..RunReport::default()
            };
            out.set("only", json!("mesh"));
            out.set("mesh", mesh_json(&study, Some(&report), region_cells(&dir)));
            out.set("seconds", json!({ "meshing": meshing.round() }));
            return Ok((out, None));
        }
        Err(e) => return Err(format!("{e} (the case is in {})", dir.display())),
    };
    let results = FlowResults::read(&case)
        .map_err(|e| format!("the results could not be read: {e} (in {})", dir.display()))?;
    let reading = Reading::new(&study, &results)?;
    out.set(
        "mesh",
        mesh_json(
            &study,
            Some(&report),
            Some((results.mesh.cells, reading.solid.mesh.cells)),
        ),
    );
    out.set("run", run_json(&study, &report));
    out.set(
        "seconds",
        json!({ "meshing": meshing.round(), "solving": solving.round() }),
    );
    out.set("temperature", reading.extremes(model));
    out.set("bodies", reading.bodies(model));
    let (rows, heat) = reading.loads(&loads);
    out.set("loads", Value::Array(rows));
    out.set("heat", heat);
    out.set("wetted", reading.wetted_all());
    if !reports.is_empty() {
        out.set("report", reading.reports(&reports));
        out.set(
            "film",
            json!(
                "W/(m²·K): the heat the faces give the fluid over their wetted area times \
                 their mean temperature above the fluid's coming in"
            ),
        );
    }
    if !probes.is_empty() {
        out.set("probes", reading.probes(model, &probes));
    }
    let png = if args::bool(args, "image", false)? {
        let (png, legend) = surface_picture(model, &results, args)?;
        out.set("legend", legend);
        Some(png)
    } else {
        None
    };
    Ok((out, png))
}

/// The cells of the fluid's and the solids' regions of a meshed case.
fn region_cells(dir: &Path) -> Option<(usize, usize)> {
    let fluid = PolyMesh::read_region(dir, FLUID_REGION).ok()?;
    let solid = PolyMesh::read_region(dir, SOLID_REGION).ok()?;
    Some((fluid.cells, solid.cells))
}

fn flow_json(study: &FlowStudy) -> Value {
    let velocity = match study.flow_type {
        FlowType::External { velocity } => velocity,
        FlowType::Internal { .. } => [0.0; 3],
    };
    let mut flow = json!({
        "velocity": velocity,
        "fluid": study.fluid.name,
        "turbulence": match study.turbulence {
            Turbulence::Laminar => "laminar",
            Turbulence::KOmegaSst { .. } => "turbulent",
        },
        "processes": study.solver.processes,
    });
    if let Some(heat) = &study.heat {
        flow.set("temperature", json!(heat.temperature));
        if let Some(g) = heat.gravity {
            flow.set("gravity", json!(g));
        }
    }
    flow
}

fn mesh_json(
    study: &FlowStudy,
    report: Option<&RunReport>,
    regions: Option<(usize, usize)>,
) -> Value {
    let mesh = &study.mesh;
    let background: u64 = study
        .background_cells()
        .iter()
        .fold(1u64, |a, &n| a.saturating_mul(n));
    let mut out = json!({
        "cell_size": args::round(mesh.cell_size),
        "surface_level": mesh.surface_level,
        "feature_level": mesh.feature_level,
        "finest": args::round(mesh.finest()),
        "max_cells": mesh.max_cells,
        "background_cells": background,
        "domain": { "min": study.domain.min.map(args::round),
            "max": study.domain.max.map(args::round) },
    });
    if let Some((fluid, solid)) = regions {
        out.set("fluid_cells", json!(fluid));
        out.set("solid_cells", json!(solid));
    }
    if let Some(report) = report {
        if let Some(cells) = report.cells {
            out.set("cells", json!(cells));
            // snappyHexMesh stops refining at the limit, without a word.
            if cells as f64 > 0.9 * mesh.max_cells as f64 {
                out.set(
                    "warning",
                    json!(
                        "the mesh is at its cell limit: its refinement stopped short of what \
                         was asked; raise \"max_cells\" or coarsen"
                    ),
                );
            }
        }
        if let Some(ok) = report.mesh_ok {
            out.set("check", json!(if ok { "ok" } else { "failed" }));
            if !ok {
                out.set("failed_checks", json!(report.failed_checks));
            }
        }
    }
    out
}

fn run_json(study: &FlowStudy, report: &RunReport) -> Value {
    // The last iteration is still running when the solver is stopped: the one before has
    // every residual.
    let done = report
        .history
        .iter()
        .rev()
        .find(|i| i.hottest.is_some())
        .or(report.history.last());
    let residuals: Value = done.map_or(json!({}), |iteration| {
        Value::Object(
            iteration
                .residuals
                .iter()
                .map(|(field, r)| (field.clone(), json!(r)))
                .collect(),
        )
    });
    let met = done.is_some_and(|i| {
        !i.residuals.is_empty() && i.residuals.iter().all(|(_, r)| *r < study.solver.residual)
    });
    let stopped = if !report.converged {
        "the iterations ran out before the residuals met their target or the temperatures \
         settled: check the heat balance"
    } else if met {
        "every residual is under the target"
    } else {
        "the bodies' hottest temperature settled (the flow's residuals are above the target, \
         as behind a blunt body or in a plume): check the heat balance"
    };
    json!({
        "iterations": report.iterations,
        "of": study.solver.iterations,
        "converged": report.converged,
        "stopped": stopped,
        "residual_target": study.solver.residual,
        "residuals": residuals,
    })
}

// ---- Reading the results --------------------------------------------------------------------

/// What the fluid takes from the faces of one label.
#[derive(Debug, Clone, Copy)]
struct Wet {
    /// The mesh's wetted faces, mm².
    area: f64,
    /// Σ area × wall temperature.
    weighted: f64,
    min: f64,
    max: f64,
    /// W into the fluid.
    watts: f64,
}

impl Default for Wet {
    fn default() -> Self {
        Self {
            area: 0.0,
            weighted: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            watts: 0.0,
        }
    }
}

impl Wet {
    fn add(&mut self, other: &Wet) {
        self.area += other.area;
        self.weighted += other.weighted;
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
        self.watts += other.watts;
    }

    /// The film these faces amount to, W/(m²·K), over the fluid coming in at `ambient` °C:
    /// heat / (area × (mean temperature − ambient)).
    fn film(&self, ambient: f64) -> Option<f64> {
        film(self.watts, self.area, self.weighted / self.area, ambient)
    }

    fn json(&self, ambient: f64) -> Value {
        let mut row = json!({ "wetted_area": args::round(self.area) });
        if self.area > 0.0 {
            row.set("mean", json!(round2(self.weighted / self.area)));
            row.set("min", json!(round2(self.min)));
            row.set("max", json!(round2(self.max)));
            row.set("watts", json!(round3(self.watts)));
            if let Some(film) = self.film(ambient) {
                row.set("film", json!(round2(film)));
            }
        } else {
            row.set(
                "warning",
                json!("the fluid touches none of these faces in the mesh"),
            );
        }
        row
    }
}

/// The film `watts` through `area` mm² at `mean` °C amount to, W/(m²·K), with the fluid at
/// `ambient` °C; `None` when the faces are no warmer or colder than the fluid.
fn film(watts: f64, area: f64, mean: f64, ambient: f64) -> Option<f64> {
    let rise = mean - ambient;
    let film = watts / (area * 1e-6 * rise);
    (area > 0.0 && rise.abs() > 1e-9 && film.is_finite()).then_some(film)
}

/// A solved cooling study, read.
struct Reading<'a> {
    study: &'a FlowStudy,
    heat: &'a Heat,
    solid: &'a oxyde_flow::results::SolidResults,
    /// What the fluid takes, by model face.
    wet: BTreeMap<u32, Wet>,
}

impl<'a> Reading<'a> {
    fn new(study: &'a FlowStudy, results: &'a FlowResults) -> Result<Self> {
        let heat = study.heat.as_ref().ok_or("the study has no heat")?;
        let solid = results
            .solid
            .as_ref()
            .ok_or("the case has no solid region: it is not a cooling study's")?;
        Ok(Self {
            study,
            heat,
            solid,
            wet: wetted(results, heat),
        })
    }

    /// The hottest and the coldest point of the bodies: the temperature, the body, the place.
    fn extremes(&self, model: &Model<'_>) -> Value {
        let mut hottest: Option<(f64, usize)> = None;
        let mut coldest: Option<(f64, usize)> = None;
        for (cell, &t) in self.solid.temperature.iter().enumerate() {
            if !t.is_finite() {
                continue;
            }
            if hottest.is_none_or(|(h, _)| t > h) {
                hottest = Some((t, cell));
            }
            if coldest.is_none_or(|(c, _)| t < c) {
                coldest = Some((t, cell));
            }
        }
        let row = |found: Option<(f64, usize)>| match found {
            Some((t, cell)) => {
                let body = self.solid.body.get(cell).copied().flatten();
                json!({ "celsius": round2(t),
                    "on": body.map_or_else(String::new, |b| model.body_name(b as u32)),
                    "at": self.solid.cell_centres.get(cell).copied().unwrap_or([0.0; 3])
                        .map(args::round) })
            }
            None => json!({}),
        };
        json!({ "min": row(coldest), "max": row(hottest) })
    }

    /// Each body's lowest, mean (by volume) and highest temperature, over its cells.
    fn bodies(&self, model: &Model<'_>) -> Value {
        let mut stats = vec![(f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0); model.bodies.len()];
        for (cell, &t) in self.solid.temperature.iter().enumerate() {
            let Some(stat) = self
                .solid
                .body
                .get(cell)
                .copied()
                .flatten()
                .and_then(|b| stats.get_mut(b))
            else {
                continue;
            };
            let volume = self.solid.cell_volumes.get(cell).copied().unwrap_or(0.0);
            stat.0 = stat.0.min(t);
            stat.1 = stat.1.max(t);
            stat.2 += t * volume;
            stat.3 += volume;
        }
        Value::Array(
            model
                .bodies
                .iter()
                .zip(stats)
                .map(|(body, (min, max, sum, volume))| {
                    if volume > 0.0 {
                        json!({ "body": body.name, "min": round2(min),
                            "mean": round2(sum / volume), "max": round2(max) })
                    } else {
                        json!({ "body": body.name,
                            "warning": "the mesh has no cell in it: use smaller cells" })
                    }
                })
                .collect(),
        )
    }

    /// The model's area on `labels`, mm².
    fn model_area(&self, labels: &[u32]) -> f64 {
        let areas = self.study.areas();
        labels.iter().filter_map(|l| areas.get(l)).sum()
    }

    /// A row per load with the heat it puts into the model (W, negative out of it), and the
    /// totals: what the loads put in, what the fluid takes, and their balance.
    fn loads(&self, loads: &[ParsedLoad]) -> (Vec<Value>, Value) {
        let first = self.solid.mesh.internal_faces();
        let mut rows = Vec::new();
        let (mut heat_in, mut other_out) = (0.0, 0.0);
        let mut held = false;
        for load in loads {
            let mut row = json!({ "load": load.name, "type": load.kind.type_name(),
                "faces": load.labels.len() });
            let watts = match load.kind {
                LoadSort::HeatPower { watts } | LoadSort::InternalHeat { watts } => Some(watts),
                // W/m² on mm².
                LoadSort::HeatFlux { flux } => Some(flux * self.model_area(&load.labels) * 1e-6),
                LoadSort::Convection {
                    coefficient,
                    ambient,
                } => {
                    // Where the fluid does not touch: the film on the solid's own faces.
                    let mut watts = 0.0;
                    for (i, label) in self.solid.boundary_labels.iter().enumerate() {
                        let on = label.is_some_and(|l| load.labels.binary_search(&l).is_ok());
                        let coupled = self.solid.boundary_coupled.get(i).copied().unwrap_or(true);
                        if !on || coupled {
                            continue;
                        }
                        let area = norm(self.solid.mesh.face_geometry(first + i).1);
                        let t = self
                            .solid
                            .boundary_temperature
                            .get(i)
                            .copied()
                            .unwrap_or(ambient);
                        watts -= coefficient * (t - ambient) * area * 1e-6;
                    }
                    Some(watts)
                }
                LoadSort::Temperature { .. } => {
                    held = true;
                    None
                }
                LoadSort::Radiation { .. } => None,
            };
            if let Some(watts) = watts {
                row.set("watts", json!(round3(watts)));
                if watts >= 0.0 {
                    heat_in += watts;
                } else {
                    other_out -= watts;
                }
            }
            rows.push(row);
        }
        let into_fluid: f64 = self.wet.values().map(|w| w.watts).sum();
        let mut heat = json!({ "in": round3(heat_in), "into_fluid": round3(into_fluid) });
        if other_out > 0.0 {
            heat.set("out_by_convection_loads", json!(round3(other_out)));
        }
        if held {
            heat.set(
                "note",
                json!(
                    "faces held at a temperature give or take what the rest leaves: there is \
                     no balance to check"
                ),
            );
        } else {
            heat.set("balance", json!(round3(heat_in - into_fluid - other_out)));
        }
        (rows, heat)
    }

    /// Every wetted face together.
    fn wetted_all(&self) -> Value {
        let mut all = Wet::default();
        for wet in self.wet.values() {
            all.add(wet);
        }
        all.json(self.heat.temperature)
    }

    /// What the fluid takes from each set of faces, and the film it amounts to.
    fn reports(&self, reports: &[(String, Vec<u32>)]) -> Value {
        Value::Array(
            reports
                .iter()
                .map(|(name, labels)| {
                    let mut sum = Wet::default();
                    for wet in labels.iter().filter_map(|l| self.wet.get(l)) {
                        sum.add(wet);
                    }
                    let mut row = sum.json(self.heat.temperature);
                    row.set("report", json!(name));
                    row.set("faces", json!(labels.len()));
                    row.set("area", json!(args::round(self.model_area(labels))));
                    row
                })
                .collect(),
        )
    }

    /// The temperature of the solids' cell nearest each point.
    fn probes(&self, model: &Model<'_>, probes: &[(String, V3)]) -> Value {
        Value::Array(
            probes
                .iter()
                .map(|(name, point)| {
                    let nearest = self
                        .solid
                        .cell_centres
                        .iter()
                        .enumerate()
                        .map(|(cell, centre)| (norm(sub(*centre, *point)), cell))
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    match nearest {
                        Some((distance, cell)) => {
                            let body = self.solid.body.get(cell).copied().flatten();
                            json!({ "probe": name,
                                "celsius": round2(self.solid.temperature.get(cell).copied()
                                    .unwrap_or(f64::NAN)),
                                "on": body.map_or_else(String::new,
                                    |b| model.body_name(b as u32)),
                                "at": self.solid.cell_centres.get(cell).copied()
                                    .unwrap_or([0.0; 3]).map(args::round),
                                "distance": args::round(distance) })
                        }
                        None => json!({ "probe": name }),
                    }
                })
                .collect(),
        )
    }
}

/// What the fluid takes through its walls, by model face: Fourier's law across each wall
/// face's half cell, (κ + cp αt) (T_face − T_cell) A / d, with the wall functions' αt in a
/// turbulent flow: `oxyde_flow`'s heat flow goal, kept face by face.
fn wetted(results: &FlowResults, heat: &Heat) -> BTreeMap<u32, Wet> {
    let mut wet: BTreeMap<u32, Wet> = BTreeMap::new();
    let (Some(cells), Some(faces)) = (&results.temperature, &results.boundary_temperature) else {
        return wet;
    };
    let first = results.mesh.internal_faces();
    for patch in results
        .mesh
        .patches
        .iter()
        .filter(|p| p.name.starts_with("wall_"))
    {
        for f in patch.start..patch.start + patch.count {
            let Some(label) = f
                .checked_sub(first)
                .and_then(|i| results.boundary_labels.get(i).copied().flatten())
            else {
                continue;
            };
            let Some(&cell) = results.mesh.owner.get(f) else {
                continue;
            };
            let cell = cell as usize;
            let (centre, area) = results.mesh.face_geometry(f);
            let a = norm(area);
            let (Some(&c), Some(&tc), Some(&tf)) = (
                results.cell_centres.get(cell),
                cells.get(cell),
                faces.get(f - first),
            ) else {
                continue;
            };
            let entry = wet.entry(label).or_default();
            entry.area += a;
            entry.weighted += a * tf;
            entry.min = entry.min.min(tf);
            entry.max = entry.max.max(tf);
            let d = dot(sub(centre, c), area) / a.max(f64::MIN_POSITIVE);
            let alphat = results
                .boundary_alphat
                .as_ref()
                .and_then(|v| v.get(f - first).copied())
                .unwrap_or(0.0);
            if d > 0.0 {
                // mm² / mm = mm: to metres.
                entry.watts +=
                    (heat.conductivity + heat.specific_heat * alphat) * (tf - tc) * a / d * 1e-3;
            }
        }
    }
    wet
}

/// The bodies' surface temperatures as colour bands, and the legend.
fn surface_picture(
    model: &Model<'_>,
    results: &FlowResults,
    args: &Value,
) -> Result<(Vec<u8>, Value)> {
    let polygons = plot::surface(results, Quantity::Temperature);
    let (min, max) = plot::range(&polygons).ok_or("the results have no surface to draw")?;
    let range = if max - min > 1e-9 {
        (min, max)
    } else {
        (min - 0.5, max + 0.5)
    };
    let mut layers: Vec<Layer> = (0..BANDS)
        .map(|band| Layer {
            mesh: Mesh::default(),
            color: Some(oxyde_sim::rainbow((band as f64 + 0.5) / BANDS as f64)),
            opacity: 1.0,
        })
        .collect();
    for polygon in &polygons {
        let t = (polygon.value - range.0) / (range.1 - range.0);
        let band = ((t * BANDS as f64) as usize).min(BANDS - 1);
        let Some(layer) = layers.get_mut(band) else {
            continue;
        };
        // A fan from the first corner: the mesh's faces are convex.
        let count = polygon.points.len() as u32;
        layer.mesh.faces.push(FaceMesh {
            positions: polygon.points.iter().map(|p| p.map(|x| x as f32)).collect(),
            triangles: (1..count.saturating_sub(1))
                .map(|k| [0, k, k + 1])
                .collect(),
        });
    }
    let mut edges = Mesh::default();
    for occurrence in &model.occurrences {
        match &occurrence.placement {
            Some(placement) => edges
                .edges
                .extend(oxyde_assembly::scene::placed(occurrence.mesh.as_ref(), placement).edges),
            None => edges.edges.extend(occurrence.mesh.edges.iter().cloned()),
        }
    }
    layers.push(Layer {
        mesh: edges,
        color: None,
        opacity: 1.0,
    });
    let views = picture::views(args::opt(args, "views"))?;
    let (width, height) = crate::looking::size(args)?;
    let png = picture::render(&layers, &views, width, height, &[], None)?;
    let legend = json!({
        "blue": round2(range.0),
        "red": round2(range.1),
        "band": round2((range.1 - range.0) / BANDS as f64),
        "colours": "blue (coldest) through cyan, green and yellow to red (hottest)",
    });
    Ok((png, legend))
}

// ---- The study document ---------------------------------------------------------------------

/// Writes the study into the model's `.oxysim` as a cooling study: its flow, its fluid, its
/// loads, and a mean temperature and a heat flow goal for each report.
fn save_study(
    model: &Model<'_>,
    name: &str,
    asked: &Asked,
    loads: &[ParsedLoad],
    overrides: &BTreeMap<String, Thermal>,
    reports: &[(String, Vec<u32>)],
) -> Result<PathBuf> {
    let mut study = FileStudy::of_type(name, StudyType::Cooling);
    study.flow = FlowSettings {
        analysis: FlowAnalysis::External {
            velocity: asked.velocity,
        },
        fluid: FileFluid {
            name: asked.fluid.name.clone(),
            density: asked.fluid.density,
            viscosity: asked.fluid.viscosity,
        },
        turbulence: match asked.turbulence {
            Turbulence::Laminar => FlowTurbulence::Laminar,
            Turbulence::KOmegaSst { intensity, length } => {
                FlowTurbulence::Turbulent { intensity, length }
            }
        },
        mesh_level: asked.level,
        iterations: asked.solver.iterations,
        residual: asked.solver.residual,
    };
    study.cooling = CoolingSettings {
        specific_heat: asked.heat.specific_heat,
        conductivity: asked.heat.conductivity,
        expansion: asked.heat.expansion,
        temperature: asked.heat.temperature,
        gravity: asked.heat.gravity,
    };
    study.thermal_materials = overrides.clone();
    study.loads = file_loads(model, loads)?;
    for (report, labels) in reports {
        for (kind, what) in [
            (FlowGoalKind::MeanTemperature, "mean temperature"),
            (FlowGoalKind::HeatFlow, "heat flow"),
        ] {
            // One set of names for the study's loads and goals.
            let base = format!("{report} ({what})");
            let goal_name = std::iter::once(base.clone())
                .chain((2..).map(|n| format!("{base} {n}")))
                .find(|candidate| {
                    !loads.iter().any(|l| &l.name == candidate)
                        && !study.goals.iter().any(|g| &g.name == candidate)
                })
                .unwrap_or(base);
            study.goals.push(FlowGoal {
                name: goal_name,
                kind,
                faces: study_faces(model, labels)?,
            });
        }
    }
    put_study(model, study)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use oxyde_format::simulation::FlowGoalKind;

    use super::*;

    fn call(session: &mut Session, name: &str, args: Value) -> Value {
        let out =
            crate::tools::call(session, name, &args).unwrap_or_else(|e| panic!("{name}: {e}"));
        serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
    }

    fn fails(session: &mut Session, args: Value) -> String {
        crate::tools::call(session, "cooling_study", &args).unwrap_err()
    }

    /// An aluminium block of `side` mm centred on the origin, as the open part.
    fn block(session: &mut Session, path: Option<&Path>, side: f64) {
        let mut args = json!({});
        if let Some(path) = path {
            args.set("path", json!(path.display().to_string()));
        }
        call(session, "new_part", args);
        call(
            session,
            "sketch",
            json!({ "plane": "front",
                "items": [{ "type": "rect", "center": [0, 0], "size": [side, side] }] }),
        );
        call(
            session,
            "extrude",
            json!({ "sketch": "Sketch1", "depth": side, "end": "mid_plane" }),
        );
        call(
            session,
            "set_material",
            json!({ "name": "Aluminium 6061-T6" }),
        );
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oxyde-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_film_is_heat_over_area_and_rise() {
        // 2 W through 1000 mm² at 60 °C into air at 20 °C: 2 / (0.001 × 40) = 50 W/(m²·K).
        assert!((film(2.0, 1000.0, 60.0, 20.0).unwrap() - 50.0).abs() < 1e-12);
        // Faces colder than the fluid take heat from it: the film is the same.
        assert!((film(-2.0, 1000.0, -20.0, 20.0).unwrap() - 50.0).abs() < 1e-12);
        assert_eq!(film(2.0, 0.0, 60.0, 20.0), None);
        assert_eq!(film(2.0, 1000.0, 20.0, 20.0), None);
        let mut both = Wet::default();
        for (area, t, watts) in [(600.0, 70.0, 1.5), (400.0, 45.0, 0.5)] {
            both.add(&Wet {
                area,
                weighted: area * t,
                min: t,
                max: t,
                watts,
            });
        }
        // The mean by area is 60 °C: the same 50.
        assert!((both.film(20.0).unwrap() - 50.0).abs() < 1e-9);
        assert_eq!((both.min, both.max), (45.0, 70.0));
    }

    #[test]
    fn the_hottest_temperature_is_read_from_the_end_of_a_log() {
        let log = "Time = 11\nMin/max T:293.15 300\nMin/max T:301 340\n\
                   \nTime = 12\nMin/max T:293.15 299.5\nMin/max T:300 333.15\n";
        assert!((hottest_of(log).unwrap() - 60.0).abs() < 1e-9);
        // The iteration still running has said nothing yet: the one before counts.
        let running = format!("{log}\nTime = 13\nSolving for fluid region fluid\n");
        assert!((hottest_of(&running).unwrap() - 60.0).abs() < 1e-9);
        assert_eq!(
            hottest_of("Time = 1\nSolving for fluid region fluid\n"),
            None
        );
    }

    #[test]
    fn a_study_that_cannot_run_says_why() {
        let mut session = Session::new();
        block(&mut session, None, 20.0);
        let heated = json!([{ "type": "internal_heat", "power": 1, "faces": { "normal": "+z" } }]);
        // Nothing moves the fluid.
        let still = fails(&mut session, json!({ "loads": heated, "only": "case" }));
        assert!(still.contains("nothing moves the fluid"), "{still}");
        let stream = json!({ "velocity": [2, 0, 0] });
        // No radiation in a cooling study.
        let radiation = fails(
            &mut session,
            json!({ "flow": stream, "only": "case", "loads": [
                { "type": "internal_heat", "power": 1, "faces": { "normal": "+z" } },
                { "type": "radiation", "emissivity": 0.9, "ambient": 20, "name": "Glow",
                  "faces": { "normal": "-z" } }] }),
        );
        assert!(
            radiation.starts_with("Glow:") && radiation.contains("no radiation"),
            "{radiation}"
        );
        // Nothing heats it.
        let cold = fails(
            &mut session,
            json!({ "flow": stream, "only": "case", "loads": [
                { "type": "convection", "coefficient": 5, "ambient": 20,
                  "faces": { "normal": "-z" } }] }),
        );
        assert!(cold.contains("nothing heats the model"), "{cold}");
        // An internal flow is the tab's.
        let internal = fails(
            &mut session,
            json!({ "flow": { "analysis": "internal" }, "loads": heated, "only": "case" }),
        );
        assert!(internal.contains("external"), "{internal}");
        // A level or cell sizes.
        let both = fails(
            &mut session,
            json!({ "flow": stream, "loads": heated, "only": "case",
                "mesh": { "level": 3, "cell_size": 5 } }),
        );
        assert!(both.contains("not both"), "{both}");
        // A domain the model does not fit in.
        let tight = fails(
            &mut session,
            json!({ "flow": stream, "loads": heated, "only": "case",
                "mesh": { "cell_size": 5 },
                "domain": { "min": [-12, -12, -12], "max": [12, 12, 12] } }),
        );
        assert!(tight.to_lowercase().contains("domain"), "{tight}");
        // More cells than a session may take.
        let huge = fails(
            &mut session,
            json!({ "flow": stream, "loads": heated, "only": "case",
                "mesh": { "level": 3, "max_cells": 50_000_000 } }),
        );
        assert!(huge.contains("max_cells"), "{huge}");
    }

    #[test]
    fn the_case_is_written_and_the_study_saved_without_openfoam() {
        let dir = folder("cooling-save");
        let mut session = Session::new();
        let part = dir.join("Block.oxyprt");
        block(&mut session, Some(&part), 20.0);
        let study = json!({
            "name": "Stream",
            "flow": { "velocity": [2, 0, 0], "turbulence": "turbulent", "iterations": 300 },
            "cooling": { "temperature": 25, "gravity": [0, -9.81, 0] },
            "mesh": { "cell_size": 10, "surface_level": 3 },
            "loads": [{ "type": "internal_heat", "power": 1, "faces": { "normal": "+z" } }],
            "thermal_materials": { "part": { "conductivity": 167 } },
            "report": [{ "name": "Front", "faces": { "normal": "+z" } }],
            "case_dir": dir.join("case").display().to_string(),
            "only": "case",
            "save": true,
        });
        // Not saved yet: there is nowhere to put the study.
        let refused = fails(&mut session, study.clone());
        assert!(refused.contains("save the part first"), "{refused}");
        call(&mut session, "save_part", json!({}));
        let out = call(&mut session, "cooling_study", study.clone());
        assert_eq!(out["only"], "case", "{out}");
        assert_eq!(out["model"], "part", "{out}");
        assert_eq!(out["flow"]["turbulence"], "turbulent", "{out}");
        // 10 mm cubes halved three times along the block.
        assert_eq!(out["mesh"]["finest"], 1.25, "{out}");
        assert_eq!(out["materials"][0]["from"], "study", "{out}");
        // The case is OpenFOAM's, with the block as its one body.
        let case = dir.join("case");
        assert!(case.join("system").join("controlDict").is_file());
        assert!(case.join("system").join("snappyHexMeshDict").is_file());
        assert_eq!(out["case"], case.display().to_string(), "{out}");

        // The study document, as the Simulation tab opens it.
        let saved = dir.join("Block.oxysim");
        assert_eq!(out["saved"], saved.display().to_string(), "{out}");
        assert!(
            out["saved_note"].as_str().unwrap().contains("level"),
            "{out}"
        );
        let file = load_simulation(&saved).unwrap();
        assert_eq!(oxyde_format::simulation::simulation_version(&file), 6);
        assert_eq!(file.model.kind, ModelKind::Part);
        assert_eq!(file.studies.len(), 1);
        let kept = &file.studies[0];
        assert_eq!(kept.name, "Stream");
        assert_eq!(kept.study_type, StudyType::Cooling);
        assert_eq!(
            kept.flow.analysis,
            FlowAnalysis::External {
                velocity: [2.0, 0.0, 0.0]
            }
        );
        assert_eq!(kept.flow.fluid.name, "Air");
        assert!(matches!(
            kept.flow.turbulence,
            FlowTurbulence::Turbulent { intensity, .. } if intensity == 0.05
        ));
        assert_eq!(kept.flow.iterations, 300);
        assert_eq!(kept.cooling.temperature, 25.0);
        assert_eq!(kept.cooling.gravity, Some([0.0, -9.81, 0.0]));
        assert_eq!(kept.cooling.specific_heat, 1006.0);
        assert_eq!(kept.loads.len(), 1);
        assert_eq!(kept.loads[0].name, "Internal Heat-1");
        assert_eq!(kept.goals.len(), 2);
        assert_eq!(kept.goals[0].name, "Front (mean temperature)");
        assert_eq!(kept.goals[0].kind, FlowGoalKind::MeanTemperature);
        assert_eq!(kept.goals[1].kind, FlowGoalKind::HeatFlow);
        assert_eq!(kept.goals[1].faces.len(), 1);
        assert_eq!(
            kept.thermal_materials
                .get("Aluminium 6061-T6")
                .map(|t| t.conductivity),
            Some(167.0)
        );
        // Beside a thermal study of the same model, and replaced under its own name.
        call(
            &mut session,
            "thermal_study",
            json!({ "name": "Still", "save": true,
                "loads": [
                    { "type": "heat_power", "power": 1, "faces": { "normal": "+z" } },
                    { "type": "convection", "coefficient": 10, "ambient": 25,
                      "faces": { "normal": "-z" } }],
                "mesh": { "mesher": "lattice", "quality": "draft", "element_size": 5 } }),
        );
        call(&mut session, "cooling_study", study);
        let file = load_simulation(&saved).unwrap();
        let names: Vec<&str> = file.studies.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Stream", "Still"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Through OpenFOAM (skipped without it, as `oxyde_flow`'s own tests are): a 20 mm
    /// aluminium cube heated by 1 W inside, in air at 2 m/s (Re 2600 on its side), laminar,
    /// on 1.25 mm cells.
    ///
    /// - The heat the fluid takes is the heat put in, within 5 %.
    /// - The film is of the order the correlations give for a body this size: a square
    ///   cylinder face on (Hilpert: Nu = 0.102 Re^0.675 Pr^⅓, 24 W/(m²·K)) and a sphere of
    ///   the same size (Whitaker, 38). A cube has no correlation of its own, its wake at
    ///   this Reynolds number is not steady and the mesh is coarse: the test holds the film
    ///   between half the lower and one and a half times the higher, an order, not a value.
    #[test]
    fn a_heated_block_in_a_stream_gives_its_heat_to_the_air() {
        let install = match Installation::find() {
            Ok(found) => found,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        eprintln!(
            "OpenFOAM {} in {}",
            install.version(),
            install.root().display()
        );
        let dir = folder("cooling-block");
        let mut session = Session::new();
        block(&mut session, None, 20.0);
        let all_faces = json!([{ "normal": "+x" }, { "normal": "-x" }, { "normal": "+y" },
            { "normal": "-y" }, { "normal": "+z" }, { "normal": "-z" }]);
        let out = call(
            &mut session,
            "cooling_study",
            json!({
                "flow": { "velocity": [2, 0, 0], "iterations": 400 },
                "mesh": { "cell_size": 10, "surface_level": 3 },
                "loads": [{ "type": "internal_heat", "power": 1, "faces": { "normal": "+z" } }],
                "report": [{ "name": "Block", "faces": all_faces },
                           { "name": "Upstream face", "faces": { "normal": "-x" } }],
                "probes": [{ "name": "middle", "point": [0, 0, 0] }],
                "case_dir": dir.display().to_string(),
            }),
        );
        eprintln!("{out}");
        let cells = out["mesh"]["cells"].as_u64().unwrap();
        assert!(cells > 5_000 && cells < 60_000, "{out}");
        assert_eq!(
            out["mesh"]["fluid_cells"].as_u64().unwrap()
                + out["mesh"]["solid_cells"].as_u64().unwrap(),
            cells,
            "{out}"
        );
        // 1 W in, 1 W into the air.
        let heat = &out["heat"];
        assert_eq!(heat["in"], 1.0, "{out}");
        assert!(
            (heat["into_fluid"].as_f64().unwrap() - 1.0).abs() < 0.05,
            "{out}"
        );
        assert!(heat["balance"].as_f64().unwrap().abs() < 0.05, "{out}");
        // The whole block: its six faces, 2400 mm², all wetted.
        let whole = &out["report"][0];
        assert_eq!(whole["faces"], 6, "{out}");
        assert!(
            (whole["area"].as_f64().unwrap() - 2400.0).abs() < 1.0,
            "{out}"
        );
        let wetted = whole["wetted_area"].as_f64().unwrap();
        assert!((wetted - 2400.0).abs() < 0.05 * 2400.0, "{out}");
        let mean = whole["mean"].as_f64().unwrap();
        let film = whole["film"].as_f64().unwrap();
        // The film is the heat over the area and the rise, as the tool says.
        let again = whole["watts"].as_f64().unwrap() / (wetted * 1e-6 * (mean - 20.0));
        assert!((film - again).abs() < 0.02 * film, "{out}");
        let air = (Fluid::air(), Heat::air());
        let reynolds = 2.0 * 0.02 / air.0.kinematic_viscosity();
        let prandtl = air.1.specific_heat * air.0.viscosity / air.1.conductivity;
        let per = air.1.conductivity / 0.02;
        let hilpert = 0.102 * reynolds.powf(0.675) * prandtl.cbrt() * per;
        let whitaker = (2.0
            + (0.4 * reynolds.sqrt() + 0.06 * reynolds.powf(2.0 / 3.0)) * prandtl.powf(0.4))
            * per;
        eprintln!(
            "heated block: {cells} cells, film {film:.1} W/(m²·K) at {mean:.1} °C; a square \
             cylinder's {hilpert:.1}, a sphere's {whitaker:.1}"
        );
        assert!(
            film > 0.5 * hilpert && film < 1.5 * whitaker,
            "film {film}: {out}"
        );
        // The face the stream hits is cooled best.
        assert!(out["report"][1]["film"].as_f64().unwrap() > film, "{out}");
        // Aluminium: the block is at one temperature, the probe's.
        let body = &out["bodies"][0];
        assert!(
            body["max"].as_f64().unwrap() - body["min"].as_f64().unwrap() < 1.0,
            "{out}"
        );
        let probe = out["probes"][0]["celsius"].as_f64().unwrap();
        assert!(
            (probe - body["mean"].as_f64().unwrap()).abs() < 1.0,
            "{out}"
        );
        assert_eq!(out["case"], dir.display().to_string(), "{out}");
        if std::env::var_os("OXYDE_FLOW_TEST_DIR").is_none() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
