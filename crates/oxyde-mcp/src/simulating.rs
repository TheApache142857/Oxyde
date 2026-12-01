//! The `thermal_study` tool: a steady-state thermal study of the open part or assembly, run
//! with the Simulation tab's own engine (`oxyde_sim`), so an agent can check how a design
//! sheds its heat without the window.
//!
//! The tool does what the tab's *Run* does: the model's solids are tessellated and labelled
//! face by face, filled with tetrahedra (Netgen through the kernel, else `oxyde_sim`'s
//! lattice mesher), the faces of different bodies found touching are bonded by contacts,
//! which conduct perfectly, and the study is solved. Loads are written with the keys of a
//! study document (`docs/FORMAT.md` §8) and their faces picked by selectors, in each part's
//! own coordinates as mates pick them. What comes back is read as numbers: the temperatures
//! of every body, the heat each load puts in or takes out and their balance, the temperature
//! at points and over faces, and optionally a picture of the colour bands.
//!
//! With `"save": true` the study is also written into the model's `.oxysim`, its faces as
//! persistent names, where the Simulation tab finds it ready to run again.
//!
//! [`cooling`] holds the `cooling_study` tool, which gathers the model the same way and
//! lets a flow carry its heat away.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use oxyde_assembly::{ComponentId, Placement};
use oxyde_format::simulation::{
    Contact as FileContact, ContactDetection, ContactKind as FileContactKind, Load as FileLoad,
    LoadKind as FileLoadKind, MeshQuality, MeshSettings, MeshSize, Mesher, ModelKind,
    SIMULATION_EXTENSION, SimulationFile, StudiedModel, Study as FileStudy, StudyFace, StudyType,
    load_simulation, save_simulation,
};
use oxyde_generative::NO_LABEL;
use oxyde_generative::material::ThermalProps;
use oxyde_generative::math::{V3, add, cross, dot, norm, scale, sub, tet_volume6};
use oxyde_generative::study::SolveOptions;
use oxyde_generative::surfaces::SurfaceMesh;
use oxyde_kernel::{
    FaceMesh, FaceSource, Kernel, Mesh, ShapeHandle, VolumeMeshError, VolumeMeshOptions,
};
use oxyde_model::{Part, Thermal};
use oxyde_occt::OcctKernel;
use oxyde_sim::mesh::FACES;
use oxyde_sim::{
    ContactCandidate, ContactKind, Facet, InternalHeat, MeshOptions, TetMesh, ThermalError,
    ThermalLoad, ThermalLoadKind, ThermalMaterial, ThermalResults, ThermalStudy,
};
use serde_json::{Value, json};

use crate::args::Set;
use crate::args::{self, Result};
use crate::assembly::{AssemblyDoc, Loaded};
use crate::geometry::Solids;
use crate::picture::{self, Layer};
use crate::select::{Kind, Scope};
use crate::session::{PartDoc, Session};
use crate::tools::ToolOutput;

mod cooling;

pub(crate) use cooling::cooling_study;

/// A mesh with more nodes than this is refused: about 10 GB with ten-node elements, which
/// a session that shares the machine should not take.
const MAX_NODES: usize = 600_000;
/// Faces of different bodies closer than this are bonded, mm: the Simulation tab's default.
const CONTACT_TOLERANCE: f64 = 0.1;
/// The largest angle between the normals at the ends of a triangle's edge, as the tab
/// tessellates the model for the mesher.
const ANGLE: f64 = 12.0 * std::f64::consts::PI / 180.0;
/// Colour bands of the picture.
const BANDS: usize = 12;
/// The Stefan–Boltzmann constant, W/(mm²·K⁴).
const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-14;
/// 0 °C in kelvin.
const KELVIN: f64 = 273.15;
/// Sub-assemblies are followed this deep, as the assembly loads them.
const MAX_DEPTH: usize = 16;

/// A part of the model: the open part, or one occurrence of a part in the assembly.
struct Occurrence<'a> {
    /// `Heatsink<1>`, or `Module<1>/Board<1>` inside a sub-assembly.
    name: String,
    /// The assembly's component holding it; `None` for the open part.
    component: Option<ComponentId>,
    /// Inside a sub-assembly: the component ids down to the part.
    path: Vec<ComponentId>,
    placement: Option<Placement>,
    part: &'a Part,
    /// The part's display mesh, in its own coordinates, for selectors.
    mesh: Cow<'a, Mesh>,
    /// Its material group: the material's name, or `part:` and the part's document id.
    key: String,
    /// The label of each face of the part's merged topology.
    labels: Vec<u32>,
}

/// One solid of the model.
struct BodyEntry {
    name: String,
    occurrence: usize,
    shape: ShapeHandle,
    /// The label of each of its faces, in its own topology's order.
    labels: Vec<u32>,
}

/// What a face label stands for.
struct FaceEntry {
    occurrence: usize,
    /// The face's index in its part's merged topology.
    face: u32,
}

/// The model as the mesher and the solver take it.
struct Model<'a> {
    assembly: bool,
    /// The model's file, once it has one.
    path: Option<PathBuf>,
    document_id: String,
    occurrences: Vec<Occurrence<'a>>,
    bodies: Vec<BodyEntry>,
    faces: Vec<FaceEntry>,
    surfaces: Vec<SurfaceMesh>,
    /// mm³, mm² and mm.
    volume: f64,
    area: f64,
    diagonal: f64,
}

/// A load of the study: what the solver takes and what a study document keeps.
struct ParsedLoad {
    name: String,
    kind: LoadSort,
    labels: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum LoadSort {
    Temperature { celsius: f64 },
    HeatPower { watts: f64 },
    HeatFlux { flux: f64 },
    Convection { coefficient: f64, ambient: f64 },
    Radiation { emissivity: f64, ambient: f64 },
    InternalHeat { watts: f64 },
}

impl LoadSort {
    fn type_name(self) -> &'static str {
        match self {
            LoadSort::Temperature { .. } => "temperature",
            LoadSort::HeatPower { .. } => "heat_power",
            LoadSort::HeatFlux { .. } => "heat_flux",
            LoadSort::Convection { .. } => "convection",
            LoadSort::Radiation { .. } => "radiation",
            LoadSort::InternalHeat { .. } => "internal_heat",
        }
    }

    /// The name the Simulation tab numbers such a load from (`Heat Power-1`).
    fn base_name(self) -> &'static str {
        match self {
            LoadSort::Temperature { .. } => "Temperature",
            LoadSort::HeatPower { .. } => "Heat Power",
            LoadSort::HeatFlux { .. } => "Heat Flux",
            LoadSort::Convection { .. } => "Convection",
            LoadSort::Radiation { .. } => "Radiation",
            LoadSort::InternalHeat { .. } => "Internal Heat",
        }
    }
}

/// Where a body's thermal properties come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Study,
    Material,
    Typical,
}

impl Source {
    fn word(self) -> &'static str {
        match self {
            Source::Study => "study",
            Source::Material => "material",
            Source::Typical => "typical",
        }
    }
}

/// Whether a study tool works on the assembly (the default when one is open) or the part,
/// with the assembly's parts loaded; a study is not saved from the Oxyde window.
fn study_target(session: &mut Session, args: &Value) -> Result<bool> {
    let on_assembly = match args::opt_str(args, "target")? {
        None => session.assembly.is_some(),
        Some("assembly") => true,
        Some("part") => false,
        Some(other) => return Err(format!("unknown target \"{other}\" (part or assembly)")),
    };
    if args::bool(args, "save", false)? && session.window {
        return Err(
            "in the Oxyde window the study document belongs to the Simulation tab: run without \
             \"save\" and set the study up there"
                .to_owned(),
        );
    }
    if on_assembly && let Some(doc) = session.assembly.as_mut() {
        let failures = doc.load_all(&mut session.kernel);
        if !failures.is_empty() {
            return Err(format!(
                "components could not be loaded: {}",
                failures.join("; ")
            ));
        }
    }
    Ok(on_assembly)
}

pub(crate) fn thermal_study(session: &mut Session, args: &Value) -> Result<ToolOutput> {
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
            run(kernel, &model, Some(doc), args)?
        } else {
            let doc = part
                .as_ref()
                .ok_or("no part is open: use new_part or open_part first")?;
            let model = gather_part(kernel, doc)?;
            run(kernel, &model, None, args)?
        }
    };
    let mut output = ToolOutput::json(&out);
    if let Some(png) = png {
        output
            .images
            .push(crate::looking::write_image(session, args, "thermal", png)?);
    }
    Ok(output)
}

// ---- The model ------------------------------------------------------------------------------

impl<'a> Model<'a> {
    fn new(assembly: bool, path: Option<PathBuf>, document_id: String, diagonal: f64) -> Self {
        Self {
            assembly,
            path,
            document_id,
            occurrences: Vec::new(),
            bodies: Vec::new(),
            faces: Vec::new(),
            surfaces: Vec::new(),
            volume: 0.0,
            area: 0.0,
            diagonal,
        }
    }

    /// Finer than any element, so the boundary is where the model is.
    fn deflection(&self) -> f64 {
        (self.diagonal * 5e-4).max(1e-3)
    }

    /// Adds a part and its solids: each tessellated, placed, and its faces labelled.
    fn add(&mut self, kernel: &OcctKernel, mut occurrence: Occurrence<'a>) -> Result<()> {
        // A part with no solid has nothing to study.
        let part: &'a Part = occurrence.part;
        let Some(body) = part.body() else {
            return Ok(());
        };
        let index = self.occurrences.len();
        occurrence.labels = vec![NO_LABEL; body.topology.faces.len()];
        let several = body.solids.len() > 1;
        for (s, solid) in body.solids.iter().enumerate() {
            let mesh = kernel
                .tessellate_for_export(solid.shape, self.deflection(), ANGLE)
                .map_err(|e| format!("meshing the faces of {} failed: {e}", occurrence.name))?;
            let mesh = match &occurrence.placement {
                Some(placement) => oxyde_assembly::scene::placed(&mesh, placement),
                None => mesh,
            };
            let base = self.faces.len() as u32;
            let count = mesh.faces.len() as u32;
            for k in 0..count {
                let face = solid.faces.start + k;
                if let Some(slot) = occurrence.labels.get_mut(face as usize) {
                    *slot = base + k;
                }
                self.faces.push(FaceEntry {
                    occurrence: index,
                    face,
                });
            }
            let surface = surface_of(&mesh, base);
            self.volume += surface.volume().abs();
            self.area += surface_area(&surface);
            self.surfaces.push(surface);
            self.bodies.push(BodyEntry {
                name: if several {
                    format!("{} (body {})", occurrence.name, s + 1)
                } else {
                    occurrence.name.clone()
                },
                occurrence: index,
                shape: solid.shape,
                labels: (base..base + count).collect(),
            });
        }
        self.occurrences.push(occurrence);
        Ok(())
    }

    fn body_name(&self, body: u32) -> String {
        self.bodies
            .get(body as usize)
            .map_or_else(|| format!("body {body}"), |b| b.name.clone())
    }

    /// The labels of the faces `selector` picks on occurrence `index`.
    fn select_in(&self, index: usize, selector: &Value) -> Result<Vec<u32>> {
        let occurrence = self
            .occurrences
            .get(index)
            .ok_or("that part is not in the study")?;
        let body = occurrence.part.body().ok_or("that part has no solid")?;
        let solids = Solids::of_body(body);
        let scope = Scope {
            solids: &solids,
            mesh: occurrence.mesh.as_ref(),
            part: Some(occurrence.part),
        };
        let picked = scope.select(Kind::Face, selector)?;
        Ok(picked
            .iter()
            .filter_map(|&f| occurrence.labels.get(f as usize).copied())
            .filter(|&label| label != NO_LABEL)
            .collect())
    }

    /// The occurrence `{"component": …, "path": […]}` names.
    fn occurrence_of(&self, doc: &AssemblyDoc, item: &Value) -> Result<usize> {
        let named = args::get(item, "component")?;
        let component = doc.component(named)?;
        if component == ComponentId::ASSEMBLY {
            return Err("faces are picked on a component, not on the assembly itself".to_owned());
        }
        let mut path = Vec::new();
        let mut loaded = doc.loaded.get(&component);
        if let Some(steps) = args::opt(item, "path") {
            let steps = steps
                .as_array()
                .ok_or("\"path\" must be a list of component names or ids")?;
            for step in steps {
                let Some(Loaded::Assembly(inner)) = loaded else {
                    return Err("\"path\" goes on past a part".to_owned());
                };
                let id = crate::assembly::component_in(&inner.file.assembly, step)?;
                path.push(id);
                loaded = inner.children.get(&id);
            }
        }
        match loaded {
            Some(Loaded::Part(_)) => {}
            Some(Loaded::Assembly(_)) => {
                return Err(format!(
                    "{named} is a sub-assembly: give \"path\" down to one of its parts"
                ));
            }
            None => return Err(format!("the file of {named} is not loaded")),
        }
        self.occurrences
            .iter()
            .position(|o| o.component == Some(component) && o.path == path)
            .ok_or_else(|| {
                format!("{named} is hidden or has no solid: it is not part of the study")
            })
    }

    /// The labels of the faces a load's or a report's `faces` names: a selector in a part,
    /// `{"component", "path", "face": selector}` items in an assembly.
    fn labels(&self, doc: Option<&AssemblyDoc>, faces: &Value) -> Result<Vec<u32>> {
        let mut labels = match doc {
            None => self.select_in(0, faces)?,
            Some(doc) => {
                let mut all = Vec::new();
                for item in args::list(faces) {
                    if !item.is_object() || item.get("component").is_none() {
                        return Err(
                            "in an assembly, \"faces\" is a list of {\"component\": name or id, \
                             \"face\": selector}"
                                .to_owned(),
                        );
                    }
                    let index = self.occurrence_of(doc, item)?;
                    all.extend(self.select_in(index, args::get(item, "face")?)?);
                }
                all
            }
        };
        labels.sort_unstable();
        labels.dedup();
        if labels.is_empty() {
            return Err("its \"faces\" name no face".to_owned());
        }
        Ok(labels)
    }

    /// The face a label stands for, as a study document writes it.
    fn study_face(&self, label: u32) -> Result<StudyFace> {
        let entry = self
            .faces
            .get(label as usize)
            .ok_or("a face of the study is missing")?;
        let occurrence = self
            .occurrences
            .get(entry.occurrence)
            .ok_or("a part of the study is missing")?;
        let name = occurrence
            .part
            .body()
            .and_then(|body| body.naming.face(entry.face))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "face {} of {} has no persistent name, so the study cannot be saved",
                    entry.face, occurrence.name
                )
            })?;
        Ok(match occurrence.component {
            Some(component) => StudyFace::component(component, occurrence.path.clone(), name),
            None => StudyFace::part(name),
        })
    }
}

/// The material group of a part: its material's name, or the part itself without one.
fn group_key(part: &Part, document_id: &str) -> String {
    match part.material() {
        Some(material) => material.name.clone(),
        None => format!("part:{document_id}"),
    }
}

fn gather_part<'a>(kernel: &OcctKernel, doc: &'a PartDoc) -> Result<Model<'a>> {
    let body = doc.part.body().ok_or("the part has no solid yet")?;
    let solids = Solids::of_body(body);
    let diagonal = solids
        .bounds(kernel)
        .map_or(100.0, |(lo, hi)| (hi - lo).length());
    let mesh = solids.mesh(kernel)?;
    let name = doc
        .path
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "part".to_owned());
    let mut model = Model::new(false, doc.path.clone(), doc.document_id.clone(), diagonal);
    model.add(
        kernel,
        Occurrence {
            name,
            component: None,
            path: Vec::new(),
            placement: None,
            part: &doc.part,
            mesh: Cow::Owned(mesh),
            key: group_key(&doc.part, &doc.document_id),
            labels: Vec::new(),
        },
    )?;
    Ok(model)
}

fn gather_assembly<'a>(kernel: &OcctKernel, doc: &'a AssemblyDoc) -> Result<Model<'a>> {
    let mut model = Model::new(
        true,
        doc.path.clone(),
        doc.file.document_id.clone(),
        doc.size(),
    );
    for component in &doc.file.assembly.components {
        // Hidden components are left out, as they are of pictures and exports.
        if component.hidden {
            continue;
        }
        let loaded = doc
            .loaded
            .get(&component.id)
            .ok_or_else(|| format!("the file of {} is not loaded", component.name))?;
        walk(
            kernel,
            &mut model,
            loaded,
            &component.document_id,
            At {
                top: component.id,
                path: Vec::new(),
                name: component.name.clone(),
                placement: component.placement,
                depth: 0,
            },
        )?;
    }
    if model.bodies.is_empty() {
        return Err("the assembly has no solid to study".to_owned());
    }
    Ok(model)
}

/// Where the walk through an assembly's components is.
struct At {
    top: ComponentId,
    path: Vec<ComponentId>,
    name: String,
    placement: Placement,
    depth: usize,
}

fn walk<'a>(
    kernel: &OcctKernel,
    model: &mut Model<'a>,
    loaded: &'a Loaded,
    document_id: &str,
    at: At,
) -> Result<()> {
    match loaded {
        Loaded::Part(part) => model.add(
            kernel,
            Occurrence {
                name: at.name,
                component: Some(at.top),
                path: at.path,
                placement: Some(at.placement),
                part: &part.part,
                mesh: Cow::Borrowed(&part.mesh),
                key: group_key(&part.part, document_id),
                labels: Vec::new(),
            },
        ),
        Loaded::Assembly(inner) => {
            if at.depth >= MAX_DEPTH {
                return Ok(());
            }
            for component in &inner.file.assembly.components {
                if component.hidden {
                    continue;
                }
                let Some(child) = inner.children.get(&component.id) else {
                    continue;
                };
                let mut path = at.path.clone();
                path.push(component.id);
                walk(
                    kernel,
                    model,
                    child,
                    &component.document_id,
                    At {
                        top: at.top,
                        path,
                        name: format!("{}/{}", at.name, component.name),
                        placement: at.placement.compose(&component.placement),
                        depth: at.depth + 1,
                    },
                )?;
            }
            Ok(())
        }
    }
}

/// A kernel mesh (one solid) as the mesher's surface, face `k` labelled `base + k`.
fn surface_of(mesh: &Mesh, base: u32) -> SurfaceMesh {
    let mut surface = SurfaceMesh::default();
    for (k, face) in mesh.faces.iter().enumerate() {
        let offset = surface.positions.len() as u32;
        surface
            .positions
            .extend(face.positions.iter().map(|p| p.map(f64::from)));
        for t in &face.triangles {
            surface.triangles.push(t.map(|i| offset + i));
            surface.labels.push(base + k as u32);
        }
    }
    surface
}

fn surface_area(surface: &SurfaceMesh) -> f64 {
    surface
        .triangles
        .iter()
        .filter_map(|t| {
            let p = |i: u32| surface.positions.get(i as usize).copied();
            let (a, b, c) = (p(t[0])?, p(t[1])?, p(t[2])?);
            Some(0.5 * norm(cross(sub(b, a), sub(c, a))))
        })
        .sum()
}

// ---- Arguments ------------------------------------------------------------------------------

fn mesh_settings(args: &Value) -> Result<MeshSettings> {
    let mut settings = MeshSettings::default();
    let Some(mesh) = args::opt(args, "mesh") else {
        return Ok(settings);
    };
    if !mesh.is_object() {
        return Err("\"mesh\" is an object: mesher, quality, element_size or density".to_owned());
    }
    settings.mesher = match args::opt_str(mesh, "mesher")? {
        None | Some("netgen") => Mesher::Netgen,
        Some("lattice") => Mesher::Lattice,
        Some(other) => return Err(format!("unknown mesher \"{other}\" (netgen or lattice)")),
    };
    settings.quality = match args::opt_str(mesh, "quality")? {
        None | Some("high") => MeshQuality::High,
        Some("draft") => MeshQuality::Draft,
        Some(other) => return Err(format!("unknown quality \"{other}\" (high or draft)")),
    };
    settings.size = match (
        args::opt_f64(mesh, "element_size")?,
        args::opt_f64(mesh, "density")?,
    ) {
        (Some(_), Some(_)) => {
            return Err("give the mesh an \"element_size\" or a \"density\", not both".to_owned());
        }
        (Some(size), None) if size > 0.0 => MeshSize::ElementSize(size),
        (Some(_), None) => return Err("\"element_size\" must be more than 0".to_owned()),
        (None, Some(density)) if (0.0..=1.0).contains(&density) => MeshSize::Automatic { density },
        (None, Some(_)) => return Err("\"density\" goes from 0 (coarse) to 1 (fine)".to_owned()),
        (None, None) => settings.size,
    };
    Ok(settings)
}

/// The element size the mesh is made with, mm: typed in, or from the density and the
/// model's volume, finer for thin models, as the Simulation tab chooses it.
fn element_size(settings: &MeshSettings, model: &Model<'_>) -> Result<f64> {
    match settings.size {
        MeshSize::ElementSize(size) => Ok(size),
        MeshSize::Automatic { density } => {
            if model.volume <= 0.0 || model.area <= 0.0 {
                return Err("the model encloses no volume".to_owned());
            }
            let cells = 400.0 * 50f64.powf(density.clamp(0.0, 1.0));
            let by_volume = (model.volume / cells).cbrt();
            // About 2V/A is a wall's thickness: two elements or so across it.
            let by_thickness = 0.6 * 2.0 * model.volume / model.area;
            let h = by_volume.min(by_thickness).max(model.diagonal / 400.0);
            // Two significant figures, as one would type it.
            let magnitude = 10f64.powf(h.log10().floor() - 1.0);
            Ok((h / magnitude).round() * magnitude)
        }
    }
}

fn parse_loads(
    model: &Model<'_>,
    doc: Option<&AssemblyDoc>,
    args: &Value,
) -> Result<Vec<ParsedLoad>> {
    let list = args::get(args, "loads")?
        .as_array()
        .ok_or("\"loads\" must be a list")?;
    let mut loads: Vec<ParsedLoad> = Vec::new();
    for (k, item) in list.iter().enumerate() {
        let sort = load_sort(item).map_err(|e| format!("load {}: {e}", k + 1))?;
        let name = match args::opt_str(item, "name")? {
            Some(name) if !name.trim().is_empty() => name.trim().to_owned(),
            _ => (1..)
                .map(|n| format!("{}-{n}", sort.base_name()))
                .find(|candidate| !taken(&loads, list, candidate))
                .unwrap_or_else(|| sort.base_name().to_owned()),
        };
        if loads.iter().any(|l| l.name == name) {
            return Err(format!("two loads are named \"{name}\""));
        }
        let labels = model
            .labels(
                doc,
                args::get(item, "faces").map_err(|e| format!("{name}: {e}"))?,
            )
            .map_err(|e| format!("{name}: {e}"))?;
        loads.push(ParsedLoad {
            name,
            kind: sort,
            labels,
        });
    }
    if loads.is_empty() {
        return Err(
            "nothing heats or cools the model: give \"loads\" (temperature, heat_power, \
             heat_flux, convection, radiation, internal_heat)"
                .to_owned(),
        );
    }
    Ok(loads)
}

/// Whether a load already has `name`, or one of the list asks for it.
fn taken(loads: &[ParsedLoad], list: &[Value], name: &str) -> bool {
    loads.iter().any(|l| l.name == name)
        || list
            .iter()
            .any(|item| item.get("name").and_then(Value::as_str).map(str::trim) == Some(name))
}

fn load_sort(item: &Value) -> Result<LoadSort> {
    if !item.is_object() {
        return Err("a load is an object with a \"type\"".to_owned());
    }
    let ambient = |item: &Value| -> Result<f64> { celsius(item, "ambient") };
    Ok(match args::str(item, "type")? {
        "temperature" => LoadSort::Temperature {
            celsius: celsius(item, "temperature")?,
        },
        "heat_power" => LoadSort::HeatPower {
            watts: args::f64(item, "power")?,
        },
        "heat_flux" => LoadSort::HeatFlux {
            flux: args::f64(item, "flux")?,
        },
        "convection" => {
            let coefficient = args::f64(item, "coefficient")?;
            if coefficient < 0.0 {
                return Err("\"coefficient\" must not be negative".to_owned());
            }
            LoadSort::Convection {
                coefficient,
                ambient: ambient(item)?,
            }
        }
        "radiation" => {
            let emissivity = args::f64(item, "emissivity")?;
            if !(0.0..=1.0).contains(&emissivity) {
                return Err("\"emissivity\" goes from 0 to 1".to_owned());
            }
            LoadSort::Radiation {
                emissivity,
                ambient: ambient(item)?,
            }
        }
        "internal_heat" => LoadSort::InternalHeat {
            watts: args::f64(item, "power")?,
        },
        other => {
            return Err(format!(
                "unknown load type \"{other}\" (temperature, heat_power, heat_flux, convection, \
                 radiation, internal_heat)"
            ));
        }
    })
}

/// A temperature in °C, not under absolute zero.
fn celsius(item: &Value, key: &str) -> Result<f64> {
    let value = args::f64(item, key)?;
    if value < -KELVIN {
        return Err(format!("\"{key}\" is under absolute zero"));
    }
    Ok(value)
}

/// The study's own thermal properties, by material group: `thermal_materials` names a
/// material, or a component (the open part: `"part"`) whose group is meant.
fn overrides(
    model: &Model<'_>,
    doc: Option<&AssemblyDoc>,
    args: &Value,
) -> Result<BTreeMap<String, Thermal>> {
    let mut out = BTreeMap::new();
    let Some(given) = args::opt(args, "thermal_materials") else {
        return Ok(out);
    };
    let given = given
        .as_object()
        .ok_or("\"thermal_materials\" is an object: a material or component name to its values")?;
    for (name, values) in given {
        let thermal = Thermal::new(
            args::f64(values, "conductivity").map_err(|e| format!("{name}: {e}"))?,
            args::opt_f64(values, "specific_heat")?.unwrap_or(0.0),
            args::opt_f64(values, "expansion")?.unwrap_or(0.0),
        );
        if !thermal.is_valid() {
            return Err(format!(
                "{name}: a conductivity above 0 (W/(m·K)) and a specific heat that is not negative"
            ));
        }
        let mut keys: Vec<String> = model
            .occurrences
            .iter()
            .filter(|o| o.key.eq_ignore_ascii_case(name))
            .map(|o| o.key.clone())
            .collect();
        if keys.is_empty() {
            match doc {
                Some(doc) => {
                    if let Ok(component) = doc.component(&Value::String(name.clone())) {
                        keys.extend(
                            model
                                .occurrences
                                .iter()
                                .filter(|o| o.component == Some(component))
                                .map(|o| o.key.clone()),
                        );
                    }
                }
                None if name == "part" => {
                    keys.extend(model.occurrences.iter().map(|o| o.key.clone()))
                }
                None => {}
            }
        }
        if keys.is_empty() {
            let mut known: Vec<&str> = model.occurrences.iter().map(|o| o.key.as_str()).collect();
            known.sort_unstable();
            known.dedup();
            return Err(format!(
                "\"thermal_materials\": \"{name}\" is neither a material of the model ({}) nor \
                 one of its components",
                known.join(", ")
            ));
        }
        for key in keys {
            out.insert(key, thermal);
        }
    }
    Ok(out)
}

/// Each body's material for the solver, and where its properties come from: the study's
/// own, else the material's, else typical values for the material's name.
fn materials(
    model: &Model<'_>,
    overrides: &BTreeMap<String, Thermal>,
) -> Result<Vec<(ThermalMaterial, Source)>> {
    model
        .bodies
        .iter()
        .map(|body| {
            let occurrence = model
                .occurrences
                .get(body.occurrence)
                .ok_or("a part of the study is missing")?;
            let material = occurrence.part.material();
            let density = material.map_or(0.0, |m| m.density.max(0.0));
            let found = if let Some(t) = overrides.get(&occurrence.key) {
                Some((t.conductivity, t.specific_heat, Source::Study))
            } else if let Some(t) = material.and_then(|m| m.thermal) {
                Some((t.conductivity, t.specific_heat, Source::Material))
            } else {
                material
                    .and_then(|m| ThermalProps::guess(&m.name, &m.category))
                    .map(|t| (t.conductivity, t.specific_heat, Source::Typical))
            };
            let usable = found
                .map(|(k, c, source)| (ThermalMaterial::new(k, c.max(0.0), density), source))
                .filter(|(m, _)| m.is_valid());
            usable.ok_or_else(|| {
                format!(
                    "{} has no known thermal conductivity: give its part a material \
                     (set_material), or \"thermal_materials\": {{\"{}\": {{\"conductivity\": \
                     W/(m·K)}}}}",
                    body.name,
                    occurrence
                        .name
                        .split('/')
                        .next()
                        .unwrap_or(&occurrence.name)
                )
            })
        })
        .collect()
}

// ---- Meshing --------------------------------------------------------------------------------

/// The model meshed: by Netgen when asked and there, else by the lattice mesher, with a
/// note saying why Netgen was not used.
fn mesh_model(
    kernel: &mut OcctKernel,
    model: &Model<'_>,
    settings: &MeshSettings,
    h: f64,
) -> Result<(TetMesh, &'static str, Option<String>)> {
    let quadratic = settings.quality == MeshQuality::High;
    // Before any work: a uniform mesh of this size would have about this many nodes, a
    // ten-node one about seven times as many (an edge node per edge).
    let per_cell = if quadratic { 7.0 } else { 1.0 };
    let estimate = (model.volume / h.powi(3) + 0.5 * model.area / h.powi(2)) * per_cell;
    if estimate > 3.0 * MAX_NODES as f64 {
        return Err(too_many_nodes(estimate, model, quadratic));
    }
    let mut note = None;
    if settings.mesher == Mesher::Netgen {
        match netgen_mesh(kernel, model, h, quadratic) {
            Ok(mesh) => return Ok((mesh, "netgen", None)),
            Err(VolumeMeshError::Unsupported) => {
                note = Some(
                    "this Oxyde was built without Netgen: the lattice mesher was used".to_owned(),
                );
            }
            Err(VolumeMeshError::Failed(why)) => {
                note = Some(format!(
                    "Netgen failed ({why}): the lattice mesher was used"
                ));
            }
            Err(VolumeMeshError::Cancelled) => return Err("cancelled".to_owned()),
        }
    }
    let options = MeshOptions {
        element_size: h,
        quadratic,
        max_nodes: MAX_NODES,
        separate_bodies: true,
    };
    let cancel = AtomicBool::new(false);
    let (mesh, _) = oxyde_sim::mesh_solids(&model.surfaces, &options, &cancel, &|_| {}).map_err(
        |e| match e {
            oxyde_sim::MeshError::TooManyNodes(n) => too_many_nodes(n as f64, model, quadratic),
            oxyde_sim::MeshError::TooFine(_) => too_many_nodes(estimate, model, quadratic),
            other => format!("meshing failed: {other}"),
        },
    )?;
    Ok((mesh, "lattice", note))
}

/// Why a mesh of about `nodes` nodes is refused, and the element size that would fit.
fn too_many_nodes(nodes: f64, model: &Model<'_>, quadratic: bool) -> String {
    let per_cell = if quadratic { 7.0 } else { 1.0 };
    let fits = (model.volume * per_cell / (0.5 * MAX_NODES as f64)).cbrt();
    let magnitude = 10f64.powf(fits.log10().floor() - 1.0);
    let fits = args::round((fits / magnitude).ceil() * magnitude);
    format!(
        "the mesh would have about {:.0} nodes, more than the {MAX_NODES} a study here may take: \
         give \"mesh\" an \"element_size\" of {fits} mm or more{}",
        nodes,
        if quadratic {
            ", or \"quality\": \"draft\" (four-node elements, a seventh of the nodes)"
        } else {
            ""
        }
    )
}

/// The solids meshed by Netgen, each on its own, into one mesh whose boundary facets carry
/// the faces' labels. An assembly's solids are meshed as placed copies, freed whatever
/// happens.
fn netgen_mesh(
    kernel: &mut OcctKernel,
    model: &Model<'_>,
    h: f64,
    quadratic: bool,
) -> std::result::Result<TetMesh, VolumeMeshError> {
    let options = VolumeMeshOptions {
        second_order: false,
        ..VolumeMeshOptions::with_size(h)
    };
    let limit = if quadratic { MAX_NODES / 7 } else { MAX_NODES };
    let mut mesh = TetMesh::default();
    for (b, body) in model.bodies.iter().enumerate() {
        let placement = model
            .occurrences
            .get(body.occurrence)
            .and_then(|o| o.placement);
        let (shape, labels, copied) = match placement {
            None => (body.shape, body.labels.clone(), false),
            Some(placement) => {
                let moved = kernel
                    .transform(body.shape, &placement.transform())
                    .map_err(|e| VolumeMeshError::Failed(e.to_string()))?;
                // The copy's faces, by their history, to the original's labels.
                let labels = moved
                    .history
                    .faces
                    .iter()
                    .map(|sources| {
                        sources
                            .iter()
                            .find_map(|s| match s {
                                FaceSource::InputFace { face, .. } => {
                                    body.labels.get(*face as usize).copied()
                                }
                                _ => None,
                            })
                            .unwrap_or(NO_LABEL)
                    })
                    .collect();
                (moved.shape, labels, true)
            }
        };
        let meshed = kernel.volume_mesh(shape, &options);
        if copied {
            kernel.release(shape);
        }
        let volume = meshed?;
        let boundary: Vec<([u32; 3], u32)> = volume
            .triangles
            .iter()
            .zip(&volume.triangle_faces)
            .map(|(t, face)| (*t, labels.get(*face as usize).copied().unwrap_or(NO_LABEL)))
            .collect();
        mesh.append_solid(&volume.nodes, &volume.tets, &boundary, b as u32);
        // Netgen has no limit of its own: the budget is checked on what it made.
        if mesh.nodes.len() > limit {
            return Err(VolumeMeshError::Failed(format!(
                "more than {MAX_NODES} nodes{}: choose a larger element size",
                if quadratic {
                    " once ten-node (\"quality\": \"draft\" keeps four-node elements)"
                } else {
                    ""
                }
            )));
        }
    }
    if quadratic {
        mesh.make_quadratic();
    }
    mesh.validate().map_err(VolumeMeshError::Failed)?;
    Ok(mesh)
}

// ---- The study ------------------------------------------------------------------------------

/// Meshes the model, solves the study and reads its results; with the picture's PNG when
/// one was asked for.
fn run(
    kernel: &mut OcctKernel,
    model: &Model<'_>,
    doc: Option<&AssemblyDoc>,
    args: &Value,
) -> Result<(Value, Option<Vec<u8>>)> {
    let name = args::opt_str(args, "name")?
        .unwrap_or("Thermal 1")
        .trim()
        .to_owned();
    if name.is_empty() {
        return Err("the study needs a name".to_owned());
    }
    let save = args::bool(args, "save", false)?;
    if save {
        // Before the work, not after it.
        model_file(model)?;
    }
    let settings = mesh_settings(args)?;
    let tolerance = match args::opt_f64(args, "contact_tolerance")? {
        None => CONTACT_TOLERANCE,
        Some(t) if t >= 0.0 => t,
        Some(_) => return Err("\"contact_tolerance\" must not be negative".to_owned()),
    };
    let loads = parse_loads(model, doc, args)?;
    let overrides = overrides(model, doc, args)?;
    let materials = materials(model, &overrides)?;
    let probes = parse_probes(args)?;
    let reports = parse_reports(model, doc, args)?;
    let h = element_size(&settings, model)?;
    let (mesh, mesher, note) = mesh_model(kernel, model, &settings, h)?;
    let candidates = if model.bodies.len() > 1 {
        oxyde_sim::detect_contacts(&mesh, tolerance.max(1e-6))
    } else {
        Vec::new()
    };
    let study = ThermalStudy {
        loads: loads
            .iter()
            .filter_map(|load| {
                let kind = match load.kind {
                    LoadSort::Temperature { celsius } => ThermalLoadKind::Temperature { celsius },
                    LoadSort::HeatPower { watts } => ThermalLoadKind::HeatPower { watts },
                    LoadSort::HeatFlux { flux } => ThermalLoadKind::HeatFlux { flux },
                    LoadSort::Convection {
                        coefficient,
                        ambient,
                    } => ThermalLoadKind::Convection {
                        coefficient,
                        ambient,
                    },
                    LoadSort::Radiation {
                        emissivity,
                        ambient,
                    } => ThermalLoadKind::Radiation {
                        emissivity,
                        ambient,
                    },
                    LoadSort::InternalHeat { .. } => return None,
                };
                Some(ThermalLoad {
                    kind,
                    labels: load.labels.clone(),
                })
            })
            .collect(),
        internal: loads
            .iter()
            .filter_map(|load| match load.kind {
                LoadSort::InternalHeat { watts } => Some(InternalHeat {
                    bodies: bodies_of(model, &load.labels),
                    watts,
                }),
                _ => None,
            })
            .collect(),
        contacts: candidates
            .iter()
            .map(|c| c.contact(ContactKind::Bonded))
            .collect(),
        transient: None,
    };
    let solver_materials: Vec<ThermalMaterial> = materials.iter().map(|(m, _)| *m).collect();
    let cancel = AtomicBool::new(false);
    let results = oxyde_sim::solve_thermal(
        &mesh,
        &solver_materials,
        &study,
        &SolveOptions::default(),
        &cancel,
        &|_| {},
    )
    .map_err(|e| match e {
        ThermalError::NotAnchored { body } => format!(
            "nothing sets the temperature of {}: put a temperature, a convection or a radiation \
             on it, or bring it within \"contact_tolerance\" of a part that has one",
            model.body_name(body)
        ),
        ThermalError::BadMaterial { body } => format!(
            "{} has no usable thermal conductivity",
            model.body_name(body)
        ),
        other => format!("the study failed: {other}"),
    })?;

    let mut out = json!({
        "study": name,
        "model": if model.assembly { "assembly" } else { "part" },
        "mesh": {
            "mesher": mesher,
            "quality": if mesh.is_quadratic() { "high" } else { "draft" },
            "element_size": args::round(h),
            "nodes": mesh.nodes.len(),
            "elements": mesh.tets.len(),
            "volume": args::round(mesh.volume()),
            "model_volume": args::round(model.volume),
        },
    });
    if let Some(note) = note {
        out.set("note", json!(note));
    }
    out.set("contacts", contacts_json(model, &candidates));
    out.set("materials", materials_json(model, &materials));
    let reading = Reading::new(&mesh, &results);
    out.set("temperature", reading.extremes(model));
    out.set("bodies", reading.bodies(model));
    let (rows, heat) = reading.loads(&loads, &solver_materials);
    out.set("loads", Value::Array(rows));
    out.set("heat", heat);
    if !probes.is_empty() {
        out.set("probes", reading.probes(model, &probes));
    }
    if !reports.is_empty() {
        out.set("report", reading.reports(&reports));
    }
    out.set(
        "solve",
        json!({
            "iterations": results.iterations,
            "residual": results.residual,
            "linear_solves": results.nonlinear_iterations,
        }),
    );
    if save {
        let saved = save_study(
            model,
            &name,
            &settings,
            &loads,
            &candidates,
            tolerance,
            &overrides,
        )?;
        out.set("saved", json!(saved.display().to_string()));
    }
    let png = if args::bool(args, "image", false)? {
        let (png, legend) = reading.picture(model, args)?;
        out.set("legend", legend);
        Some(png)
    } else {
        None
    };
    Ok((out, png))
}

/// The bodies the faces `labels` belong to, in order.
fn bodies_of(model: &Model<'_>, labels: &[u32]) -> Vec<u32> {
    let mut bodies: Vec<u32> = model
        .bodies
        .iter()
        .enumerate()
        .filter(|(_, body)| body.labels.iter().any(|l| labels.binary_search(l).is_ok()))
        .map(|(b, _)| b as u32)
        .collect();
    bodies.dedup();
    bodies
}

fn parse_probes(args: &Value) -> Result<Vec<(String, V3)>> {
    let Some(list) = args::opt(args, "probes") else {
        return Ok(Vec::new());
    };
    args::list(list)
        .into_iter()
        .enumerate()
        .map(|(k, item)| {
            let p = args::point3(args::get(item, "point")?, "a probe's \"point\"")?;
            let name = args::opt_str(item, "name")?
                .map_or_else(|| format!("Probe-{}", k + 1), str::to_owned);
            Ok((name, [p.x, p.y, p.z]))
        })
        .collect()
}

fn parse_reports(
    model: &Model<'_>,
    doc: Option<&AssemblyDoc>,
    args: &Value,
) -> Result<Vec<(String, Vec<u32>)>> {
    let Some(list) = args::opt(args, "report") else {
        return Ok(Vec::new());
    };
    args::list(list)
        .into_iter()
        .enumerate()
        .map(|(k, item)| {
            let name = args::opt_str(item, "name")?
                .map_or_else(|| format!("Report-{}", k + 1), str::to_owned);
            let labels = model
                .labels(doc, args::get(item, "faces")?)
                .map_err(|e| format!("{name}: {e}"))?;
            Ok((name, labels))
        })
        .collect()
}

/// The contacts found, a row per pair of bodies.
fn contacts_json(model: &Model<'_>, candidates: &[ContactCandidate]) -> Value {
    let mut pairs: BTreeMap<(u32, u32), (usize, f64, f64)> = BTreeMap::new();
    for c in candidates {
        let entry = pairs.entry((c.body_a, c.body_b)).or_insert((0, 0.0, 0.0));
        entry.0 += 1;
        entry.1 += c.area;
        entry.2 = entry.2.max(c.gap);
    }
    Value::Array(
        pairs
            .into_iter()
            .map(|((a, b), (faces, area, gap))| {
                json!({ "a": model.body_name(a), "b": model.body_name(b), "face_pairs": faces,
                    "area": args::round(area), "gap": args::round(gap) })
            })
            .collect(),
    )
}

/// The conductivity each material group was solved with, and where it comes from.
fn materials_json(model: &Model<'_>, materials: &[(ThermalMaterial, Source)]) -> Value {
    let mut groups: Vec<(String, f64, Source, usize)> = Vec::new();
    for (body, (material, source)) in model.bodies.iter().zip(materials) {
        let key = model
            .occurrences
            .get(body.occurrence)
            .map_or_else(String::new, |o| o.key.clone());
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(group) => group.3 += 1,
            None => groups.push((key, material.conductivity, *source, 1)),
        }
    }
    Value::Array(
        groups
            .into_iter()
            .map(|(key, conductivity, source, bodies)| {
                json!({ "group": key, "conductivity": conductivity, "from": source.word(),
                    "bodies": bodies })
            })
            .collect(),
    )
}

/// A solved study, read: the mesh, its temperatures, and each node's body.
struct Reading<'a> {
    mesh: &'a TetMesh,
    results: &'a ThermalResults,
    /// A body holding each node (`u32::MAX` for a node in no element).
    node_body: Vec<u32>,
}

impl<'a> Reading<'a> {
    fn new(mesh: &'a TetMesh, results: &'a ThermalResults) -> Self {
        let mut node_body = vec![u32::MAX; mesh.nodes.len()];
        for e in 0..mesh.tets.len() {
            let body = mesh.bodies.get(e).copied().unwrap_or(u32::MAX);
            for node in element_nodes(mesh, e) {
                if let Some(slot) = node_body.get_mut(node as usize) {
                    *slot = body;
                }
            }
        }
        Self {
            mesh,
            results,
            node_body,
        }
    }

    fn temperature(&self, node: u32) -> f64 {
        self.results
            .temperature
            .get(node as usize)
            .copied()
            .unwrap_or(f64::NAN)
    }

    fn point(&self, node: u32) -> V3 {
        self.mesh
            .nodes
            .get(node as usize)
            .copied()
            .unwrap_or([0.0; 3])
    }

    /// The hottest and the coldest node: the temperature, the body and the point.
    fn extremes(&self, model: &Model<'_>) -> Value {
        let summary = self.results.summary();
        let row = |(value, node): (f64, u32)| {
            let body = self
                .node_body
                .get(node as usize)
                .copied()
                .unwrap_or(u32::MAX);
            json!({ "celsius": round2(value), "on": model.body_name(body),
                "at": self.point(node).map(args::round) })
        };
        json!({ "min": row(summary.min_temperature), "max": row(summary.max_temperature) })
    }

    /// Each body's lowest, mean (by volume) and highest temperature.
    fn bodies(&self, model: &Model<'_>) -> Value {
        let mut stats = vec![(f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0); model.bodies.len()];
        for e in 0..self.mesh.tets.len() {
            let Some(&body) = self.mesh.bodies.get(e) else {
                continue;
            };
            let Some(stat) = stats.get_mut(body as usize) else {
                continue;
            };
            let nodes = element_nodes(self.mesh, e);
            for &node in &nodes {
                let t = self.temperature(node);
                stat.0 = stat.0.min(t);
                stat.1 = stat.1.max(t);
            }
            let volume = self.mesh.tet_volume(e).unwrap_or(0.0);
            let corners: f64 = nodes.iter().take(4).map(|&n| self.temperature(n)).sum();
            // The mean of the element's interpolation: the corners' for four nodes; for ten,
            // the corners weigh −1/20 each and the edge nodes 1/5.
            let mean = if nodes.len() == 10 {
                let edges: f64 = nodes.iter().skip(4).map(|&n| self.temperature(n)).sum();
                edges / 5.0 - corners / 20.0
            } else {
                corners / 4.0
            };
            stat.2 += mean * volume;
            stat.3 += volume;
        }
        Value::Array(
            model
                .bodies
                .iter()
                .zip(stats)
                .map(|(body, (min, max, sum, volume))| {
                    json!({ "body": body.name, "min": round2(min),
                        "mean": round2(if volume > 0.0 { sum / volume } else { f64::NAN }),
                        "max": round2(max) })
                })
                .collect(),
        )
    }

    /// The area (mm²) and mean temperature of a facet.
    fn facet(&self, facet: &Facet) -> (f64, f64) {
        let area = norm(self.mesh.facet_area_normal(facet));
        // The integral of the facet's interpolation: its three edge nodes' mean for a
        // six-node triangle (the corners weigh nothing), else its corners' mean.
        let nodes = match self.mesh.facet_edge_nodes(facet) {
            Some(mids) => mids,
            None => self.mesh.facet_corners(facet),
        };
        let mean = nodes.iter().map(|&n| self.temperature(n)).sum::<f64>() / 3.0;
        (area, mean)
    }

    /// Every node of a facet.
    fn facet_nodes(&self, facet: &Facet) -> Vec<u32> {
        let mut nodes = self.mesh.facet_corners(facet).to_vec();
        if let Some(mids) = self.mesh.facet_edge_nodes(facet) {
            nodes.extend(mids);
        }
        nodes
    }

    /// The gradient of the temperature in an element, K/mm, from its corners.
    fn gradient(&self, element: u32) -> Option<V3> {
        let tet = self.mesh.tets.get(element as usize)?;
        let p = tet.map(|n| self.point(n));
        let six_volumes = tet_volume6(p[0], p[1], p[2], p[3]);
        if six_volumes.abs() < 1e-30 {
            return None;
        }
        // ∇Nᵢ = −(the outward area vector of the face opposite corner i) / 3V.
        let mut gradient = [0.0; 3];
        for (corner, face) in FACES.iter().enumerate() {
            let [a, b, c] = face.map(|k| p.get(k).copied().unwrap_or([0.0; 3]));
            let area_normal = scale(cross(sub(b, a), sub(c, a)), 0.5);
            let t = self.temperature(tet.get(corner).copied()?);
            gradient = add(gradient, scale(area_normal, -t / (six_volumes / 2.0)));
        }
        Some(gradient)
    }

    /// A row per load: the faces' area found on the mesh, the heat it puts into the model
    /// at the solution (W, negative out of it); and the totals with their balance.
    fn loads(&self, loads: &[ParsedLoad], materials: &[ThermalMaterial]) -> (Vec<Value>, Value) {
        let mut rows = Vec::new();
        let (mut heat_in, mut heat_out) = (0.0, 0.0);
        let mut estimated = false;
        for load in loads {
            let facets: Vec<&Facet> = self
                .mesh
                .facets
                .iter()
                .filter(|f| load.labels.binary_search(&f.label).is_ok())
                .collect();
            let mut area = 0.0;
            let mut weighted = 0.0;
            let mut watts = 0.0;
            for facet in &facets {
                let (a, mean) = self.facet(facet);
                area += a;
                weighted += a * mean;
                watts += match load.kind {
                    // W/m² on mm².
                    LoadSort::HeatFlux { flux } => flux * a * 1e-6,
                    LoadSort::Convection {
                        coefficient,
                        ambient,
                    } => -coefficient * (mean - ambient) * a * 1e-6,
                    LoadSort::Radiation {
                        emissivity,
                        ambient,
                    } => {
                        -emissivity
                            * STEFAN_BOLTZMANN
                            * ((mean + KELVIN).powi(4) - (ambient + KELVIN).powi(4))
                            * a
                    }
                    LoadSort::Temperature { .. } => {
                        // What conduction brings in through the held facet: k ∇T · n A.
                        let k = self
                            .mesh
                            .bodies
                            .get(facet.tet as usize)
                            .and_then(|&b| materials.get(b as usize))
                            .map_or(0.0, |m| m.conductivity * 1e-3);
                        self.gradient(facet.tet)
                            .map_or(0.0, |g| k * dot(g, self.mesh.facet_area_normal(facet)))
                    }
                    LoadSort::HeatPower { .. } | LoadSort::InternalHeat { .. } => 0.0,
                };
            }
            match load.kind {
                LoadSort::HeatPower { watts: w } if area > 0.0 => watts = w,
                LoadSort::InternalHeat { watts: w } => watts = w,
                LoadSort::Temperature { .. } => estimated = true,
                _ => {}
            }
            if watts >= 0.0 {
                heat_in += watts;
            } else {
                heat_out -= watts;
            }
            let mut row = json!({ "load": load.name, "type": load.kind.type_name(),
                "faces": load.labels.len(), "area": args::round(area),
                "watts": round3(watts) });
            if area > 0.0 {
                row.set("mean_celsius", json!(round2(weighted / area)));
            } else {
                row.set(
                    "warning",
                    json!("no facet of the mesh lies on these faces: use smaller elements"),
                );
            }
            rows.push(row);
        }
        let mut heat = json!({ "in": round3(heat_in), "out": round3(heat_out),
            "balance": round3(heat_in - heat_out) });
        if estimated {
            heat.set(
                "note",
                Value::String(
                    "the heat through faces held at a temperature is estimated from the \
                     elements' gradients"
                        .to_owned(),
                ),
            );
        }
        (rows, heat)
    }

    /// The temperature at the node nearest each point.
    fn probes(&self, model: &Model<'_>, probes: &[(String, V3)]) -> Value {
        Value::Array(
            probes
                .iter()
                .map(|(name, point)| {
                    let nearest = self
                        .mesh
                        .nodes
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (norm(sub(*p, *point)), i as u32))
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    match nearest {
                        Some((distance, node)) => {
                            let body = self.node_body.get(node as usize).copied();
                            json!({ "probe": name, "celsius": round2(self.temperature(node)),
                                "on": model.body_name(body.unwrap_or(u32::MAX)),
                                "at": self.point(node).map(args::round),
                                "distance": args::round(distance) })
                        }
                        None => json!({ "probe": name }),
                    }
                })
                .collect(),
        )
    }

    /// The mean (by area), lowest and highest temperature over each set of faces.
    fn reports(&self, reports: &[(String, Vec<u32>)]) -> Value {
        Value::Array(
            reports
                .iter()
                .map(|(name, labels)| {
                    let (mut area, mut weighted) = (0.0, 0.0);
                    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
                    for facet in &self.mesh.facets {
                        if labels.binary_search(&facet.label).is_err() {
                            continue;
                        }
                        let (a, mean) = self.facet(facet);
                        area += a;
                        weighted += a * mean;
                        for node in self.facet_nodes(facet) {
                            let t = self.temperature(node);
                            min = min.min(t);
                            max = max.max(t);
                        }
                    }
                    if area > 0.0 {
                        json!({ "report": name, "area": args::round(area),
                            "min": round2(min), "mean": round2(weighted / area),
                            "max": round2(max) })
                    } else {
                        json!({ "report": name,
                            "warning": "no facet of the mesh lies on these faces" })
                    }
                })
                .collect(),
        )
    }

    /// The temperatures as colour bands on the model, and the legend: each band's range.
    fn picture(&self, model: &Model<'_>, args: &Value) -> Result<(Vec<u8>, Value)> {
        let summary = self.results.summary();
        let (min, max) = (summary.min_temperature.0, summary.max_temperature.0);
        let range = if max - min > 1e-9 {
            (min, max)
        } else {
            (min - 0.5, max + 0.5)
        };
        let bands = oxyde_sim::bands(
            self.mesh,
            &self.mesh.nodes,
            &self.results.temperature,
            range,
            BANDS,
        );
        let mut layers: Vec<Layer> = (0..BANDS)
            .map(|band| Layer {
                mesh: Mesh::default(),
                color: Some(oxyde_sim::rainbow((band as f64 + 0.5) / BANDS as f64)),
                opacity: 1.0,
            })
            .collect();
        for band in bands {
            if let Some(layer) = layers.get_mut(band.band as usize) {
                layer.mesh.faces.push(FaceMesh {
                    positions: band.positions,
                    triangles: band.triangles,
                });
            }
        }
        // The model's own edges over the bands, so its shape reads.
        let mut edges = Mesh::default();
        for occurrence in &model.occurrences {
            match &occurrence.placement {
                Some(placement) => edges.edges.extend(
                    oxyde_assembly::scene::placed(occurrence.mesh.as_ref(), placement).edges,
                ),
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
        let step = (range.1 - range.0) / BANDS as f64;
        let legend = json!({
            "blue": round2(range.0),
            "red": round2(range.1),
            "band": round2(step),
            "colours": "blue (coldest) through cyan, green and yellow to red (hottest)",
        });
        Ok((png, legend))
    }
}

/// Every node of element `e`: its corners, then its edge nodes when it has them.
fn element_nodes(mesh: &TetMesh, e: usize) -> Vec<u32> {
    let mut nodes: Vec<u32> = mesh.tets.get(e).map_or_else(Vec::new, |t| t.to_vec());
    if let Some(edges) = mesh.edge_nodes.as_ref().and_then(|all| all.get(e)) {
        nodes.extend(edges);
    }
    nodes
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

// ---- The study document ---------------------------------------------------------------------

/// The model's file, which a study document sits next to: there once the model is saved.
fn model_file<'m>(model: &'m Model<'_>) -> Result<&'m PathBuf> {
    let what = if model.assembly { "assembly" } else { "part" };
    model
        .path
        .as_ref()
        .filter(|path| path.is_file())
        .ok_or_else(|| format!("save the {what} first: its study is written next to its file"))
}

/// Writes the study into the model's `.oxysim`, next to it: added, or in place of the study
/// of the same name. The contacts found are kept as automatic ones, so the Simulation tab
/// solves what was solved here.
fn save_study(
    model: &Model<'_>,
    name: &str,
    settings: &MeshSettings,
    loads: &[ParsedLoad],
    candidates: &[ContactCandidate],
    tolerance: f64,
    overrides: &BTreeMap<String, Thermal>,
) -> Result<PathBuf> {
    let study_faces = |labels: &[u32]| study_faces(model, labels);
    let mut study = FileStudy::of_type(name, StudyType::Thermal);
    study.mesh = *settings;
    study.thermal_materials = overrides.clone();
    study.loads = file_loads(model, loads)?;
    let mut number = 0;
    for candidate in candidates {
        let contact_name = loop {
            number += 1;
            let candidate_name = format!("Contact-{number}");
            if !loads.iter().any(|l| l.name == candidate_name) {
                break candidate_name;
            }
        };
        study.contacts.push(FileContact {
            name: contact_name,
            kind: FileContactKind::Bonded,
            a: study_faces(&[candidate.a_label])?,
            b: study_faces(&[candidate.b_label])?,
            offset: 0.0,
            detection: ContactDetection::Automatic {
                tolerance: tolerance.max(1e-6),
            },
            suppressed: false,
        });
    }
    put_study(model, study)
}

/// The faces of `labels` as a study document names them.
fn study_faces(model: &Model<'_>, labels: &[u32]) -> Result<Vec<StudyFace>> {
    labels.iter().map(|&l| model.study_face(l)).collect()
}

/// The loads as a study document keeps them.
fn file_loads(model: &Model<'_>, loads: &[ParsedLoad]) -> Result<Vec<FileLoad>> {
    loads
        .iter()
        .map(|load| {
            let faces = study_faces(model, &load.labels)?;
            Ok(FileLoad {
                name: load.name.clone(),
                kind: match load.kind {
                    LoadSort::Temperature { celsius } => {
                        FileLoadKind::Temperature { faces, celsius }
                    }
                    LoadSort::HeatPower { watts } => FileLoadKind::HeatPower { faces, watts },
                    LoadSort::HeatFlux { flux } => FileLoadKind::HeatFlux { faces, flux },
                    LoadSort::Convection {
                        coefficient,
                        ambient,
                    } => FileLoadKind::Convection {
                        faces,
                        coefficient,
                        ambient,
                    },
                    LoadSort::Radiation {
                        emissivity,
                        ambient,
                    } => FileLoadKind::Radiation {
                        faces,
                        emissivity,
                        ambient,
                    },
                    LoadSort::InternalHeat { watts } => FileLoadKind::InternalHeat { faces, watts },
                },
                suppressed: false,
            })
        })
        .collect()
}

/// Puts `study` into the model's `.oxysim`, next to the model: added, or in place of the
/// study of the same name; the document is made when the model has none yet.
fn put_study(model: &Model<'_>, study: FileStudy) -> Result<PathBuf> {
    let path = model_file(model)?;
    let kind = if model.assembly {
        ModelKind::Assembly
    } else {
        ModelKind::Part
    };
    let study_path = path.with_extension(SIMULATION_EXTENSION);
    let mut file = if study_path.is_file() {
        let file =
            load_simulation(&study_path).map_err(|e| format!("{}: {e}", study_path.display()))?;
        if file.model.kind != kind {
            return Err(format!(
                "{} is about another kind of model",
                study_path.display()
            ));
        }
        file
    } else {
        SimulationFile::new(StudiedModel {
            kind,
            path: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            document_id: model.document_id.clone(),
        })
    };
    match file.studies.iter_mut().find(|s| s.name == study.name) {
        Some(existing) => *existing = study,
        None => file.studies.push(study),
    }
    save_simulation(&study_path, &file).map_err(|e| format!("{}: {e}", study_path.display()))?;
    Ok(study_path)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn call(session: &mut Session, name: &str, args: Value) -> Value {
        let out =
            crate::tools::call(session, name, &args).unwrap_or_else(|e| panic!("{name}: {e}"));
        serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
    }

    /// A 20 × 20 aluminium bar, `length` long along X from the origin, as the open part.
    fn bar(session: &mut Session, path: Option<&Path>, length: f64) {
        let mut args = json!({});
        if let Some(path) = path {
            args.set("path", json!(path.display().to_string()));
        }
        call(session, "new_part", args);
        call(
            session,
            "sketch",
            json!({ "plane": "front",
                "items": [{ "type": "rect", "corner": [0, 0], "size": [length, 20] }] }),
        );
        call(
            session,
            "extrude",
            json!({ "sketch": "Sketch1", "depth": 20 }),
        );
        call(
            session,
            "set_material",
            json!({ "name": "Aluminium 6061-T6" }),
        );
    }

    /// The steady temperature at `x` mm along a 200 mm bar of conductivity 167 held at
    /// 100 °C at x = 0 and convected to 20 °C at its other end (h = 50 W/m²·K): the bar
    /// (L / kA) and the film (1 / hA) in series.
    fn bar_theory(x: f64) -> f64 {
        let (k, h, length) = (167.0, 50.0, 0.2);
        let area = 0.02 * 0.02;
        let power = 80.0 / (length / (k * area) + 1.0 / (h * area));
        100.0 - power * (x * 1e-3) / (k * area)
    }

    #[test]
    fn a_bar_part_conducts_heat_as_theory_says() {
        let mut session = Session::new();
        bar(&mut session, None, 200.0);
        let out = call(
            &mut session,
            "thermal_study",
            json!({
                "loads": [
                    { "type": "temperature", "temperature": 100, "faces": { "normal": "-x" } },
                    { "type": "convection", "coefficient": 50, "ambient": 20,
                      "faces": { "normal": "+x" } },
                ],
                "thermal_materials": { "Aluminium 6061-T6": { "conductivity": 167 } },
                "mesh": { "mesher": "lattice", "element_size": 4 },
                "probes": [ { "point": [50, 10, 10] }, { "point": [150, 10, 10] },
                            { "name": "end", "point": [200, 10, 10] } ],
                "report": [ { "name": "cooled", "faces": { "normal": "+x" } } ],
            }),
        );
        assert_eq!(out["model"], "part", "{out}");
        assert_eq!(out["materials"][0]["from"], "study", "{out}");
        for probe in out["probes"].as_array().unwrap() {
            let x = probe["at"][0].as_f64().unwrap();
            let t = probe["celsius"].as_f64().unwrap();
            assert!(
                (t - bar_theory(x)).abs() < 0.01 * 80.0,
                "{t} °C at x = {x}, theory {} °C",
                bar_theory(x)
            );
        }
        let end = out["report"][0]["mean"].as_f64().unwrap();
        assert!((end - bar_theory(200.0)).abs() < 0.8, "{out}");
        // The film takes out what theory says for the cooled face as meshed (the lattice
        // mesher bevels its edges, and the tool says what area is left), integrated over its
        // facets. What comes in at the held end is only estimated, from the gradients of the
        // elements on it: within 15 % on this mesh.
        let heat = &out["heat"];
        let (heat_in, heat_out) = (heat["in"].as_f64().unwrap(), heat["out"].as_f64().unwrap());
        let film = out["loads"][1]["area"].as_f64().unwrap() * 1e-6;
        assert!((320e-6..=400e-6).contains(&film), "{out}");
        let power = 80.0 / (0.2 / (167.0 * 4e-4) + 1.0 / (50.0 * film));
        assert!((heat_out - power).abs() < 0.03 * power, "{out}");
        assert!((heat_in - power).abs() < 0.15 * power, "{out}");
        assert!(
            heat["note"].as_str().unwrap().contains("estimated"),
            "{out}"
        );
    }

    #[test]
    fn heat_crosses_the_contact_of_two_parts_and_the_study_is_saved() {
        let dir = std::env::temp_dir().join(format!("oxyde-mcp-thermal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut session = Session::new();
        let block = dir.join("Block.oxyprt");
        bar(&mut session, Some(&block), 100.0);
        call(&mut session, "save_part", json!({}));
        let assembly = dir.join("Bar.oxyasm");
        call(
            &mut session,
            "new_assembly",
            json!({ "path": assembly.display().to_string() }),
        );
        call(
            &mut session,
            "add_component",
            json!({ "file": "Block.oxyprt" }),
        );
        call(
            &mut session,
            "add_component",
            json!({ "file": "Block.oxyprt", "position": [100, 0, 0] }),
        );
        call(
            &mut session,
            "add_mate",
            json!({ "kind": "coincident",
                    "a": { "component": "Block<1>", "face": { "normal": "+x" } },
                    "b": { "component": "Block<2>", "face": { "normal": "-x" } } }),
        );
        let study = json!({
            "loads": [
                { "type": "heat_power", "power": 10,
                  "faces": [{ "component": "Block<1>", "face": { "normal": "-x" } }] },
                { "type": "convection", "coefficient": 200, "ambient": 20,
                  "faces": [{ "component": "Block<2>", "face": { "normal": "+x" } }] },
            ],
            "thermal_materials": { "Block<1>": { "conductivity": 167 } },
            "mesh": { "mesher": "lattice", "quality": "draft", "element_size": 4 },
            "save": true,
        });
        // Not saved yet: there is nowhere to put the study.
        let refused = crate::tools::call(&mut session, "thermal_study", &study).unwrap_err();
        assert!(refused.contains("save the assembly first"), "{refused}");
        call(&mut session, "save_assembly", json!({}));
        let out = call(&mut session, "thermal_study", study.clone());
        assert_eq!(out["model"], "assembly", "{out}");
        assert_eq!(out["mesh"]["quality"], "draft", "{out}");
        let contacts = out["contacts"].as_array().unwrap();
        assert_eq!(contacts.len(), 1, "{out}");
        assert_eq!(contacts[0]["a"], "Block<1>", "{out}");
        assert_eq!(contacts[0]["b"], "Block<2>", "{out}");
        // 10 W in, 10 W out through the film: the heat crossed the contact.
        let heat = &out["heat"];
        assert!((heat["in"].as_f64().unwrap() - 10.0).abs() < 1e-9, "{out}");
        assert!(heat["balance"].as_f64().unwrap().abs() < 0.1, "{out}");
        // The film holds the far end at 20 + P / hA, with A the cooled face as meshed (the
        // lattice mesher bevels its edges, and the tool says what area is left); the bar
        // adds P L / kA up to the heated end, a little more through the bevelled section.
        let film = out["loads"][1]["area"].as_f64().unwrap() * 1e-6;
        assert!((320e-6..=400e-6).contains(&film), "{out}");
        let cold = 20.0 + 10.0 / (200.0 * film);
        let rise = 10.0 * 0.2 / (167.0 * 4e-4);
        let max = out["temperature"]["max"]["celsius"].as_f64().unwrap();
        let min = out["temperature"]["min"]["celsius"].as_f64().unwrap();
        assert!(
            (min - cold).abs() < 0.03 * (cold - 20.0),
            "{min} for {cold}: {out}"
        );
        assert!(
            (max - min - rise).abs() < 0.08 * rise,
            "{} along the bar for {rise}: {out}",
            max - min
        );
        assert_eq!(out["temperature"]["max"]["on"], "Block<1>", "{out}");

        // The study document, as the Simulation tab opens it.
        let saved = dir.join("Bar.oxysim");
        assert_eq!(out["saved"], saved.display().to_string(), "{out}");
        let file = load_simulation(&saved).unwrap();
        assert_eq!(file.model.kind, ModelKind::Assembly);
        assert_eq!(file.model.path, "Bar.oxyasm");
        assert_eq!(file.studies.len(), 1);
        let kept = &file.studies[0];
        assert_eq!(kept.name, "Thermal 1");
        assert_eq!(kept.study_type, StudyType::Thermal);
        assert_eq!(kept.mesh.quality, MeshQuality::Draft);
        assert_eq!(kept.loads.len(), 2);
        assert_eq!(kept.loads[0].name, "Heat Power-1");
        assert!(matches!(
            &kept.loads[0].kind,
            FileLoadKind::HeatPower { faces, watts }
                if *watts == 10.0 && faces.len() == 1 && faces[0].component.is_some()
        ));
        assert_eq!(kept.contacts.len(), 1);
        assert_eq!(
            kept.thermal_materials
                .get("Aluminium 6061-T6")
                .map(|t| t.conductivity),
            Some(167.0)
        );
        // Run again under the same name: the study is replaced, not added.
        call(&mut session, "thermal_study", study);
        assert_eq!(load_simulation(&saved).unwrap().studies.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_study_that_cannot_run_says_why() {
        let mut session = Session::new();
        bar(&mut session, None, 50.0);
        let fails = |session: &mut Session, args: Value| {
            crate::tools::call(session, "thermal_study", &args).unwrap_err()
        };
        // Heat in and nothing to set the temperature level.
        let floating = fails(
            &mut session,
            json!({ "loads": [{ "type": "heat_power", "power": 1, "faces": { "normal": "-x" } }],
                "mesh": { "mesher": "lattice", "element_size": 5 } }),
        );
        assert!(
            floating.contains("nothing sets the temperature"),
            "{floating}"
        );
        // A selector that picks nothing names its load.
        let nothing = fails(
            &mut session,
            json!({ "loads": [{ "type": "temperature", "temperature": 20, "name": "Cold",
                "faces": { "surface": "cylinder" } }] }),
        );
        assert!(nothing.starts_with("Cold:"), "{nothing}");
        // Elements far too small are refused before any memory is taken.
        let fine = fails(
            &mut session,
            json!({ "loads": [{ "type": "temperature", "temperature": 20,
                "faces": { "normal": "-x" } }],
                "mesh": { "mesher": "lattice", "element_size": 0.05 } }),
        );
        assert!(fine.contains("element_size"), "{fine}");
    }
}
