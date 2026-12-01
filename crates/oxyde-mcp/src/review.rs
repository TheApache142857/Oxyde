//! The review: what a careful CAD user would point out in a part or an assembly before it is
//! handed on, so that what an assistant makes through the server is a model a person can use
//! and edit, not a picture that looks right.
//!
//! A part should be one solid that rebuilds without a failed feature, sit on the origin
//! (centred on it, or starting at it, along each axis), start from a sketch on a standard
//! plane, have every sketch fully defined, and be modelled rather than imported. An
//! assembly should have one component fixed at the origin and every other one held by mates,
//! its mates met, and no two parts in each other.
//!
//! Errors stop `save_part` and `save_assembly` until they are fixed, or accepted with a
//! reason (`accept`); warnings are reported with every save and in `part_info` and
//! `assembly_info`.

use std::collections::BTreeMap;

use oxyde_assembly::{ComponentId, MateStatus, Placement};
use oxyde_kernel::{BooleanOp, Kernel, ShapeHandle};
use oxyde_model::{FeatureKind, FeatureStatus, SketchPlane};
use serde_json::{Value, json};

use crate::args::{self, Result};
use crate::geometry;
use crate::session::Session;
use crate::tools::ToolOutput;

/// How far from the origin, as a share of the part's size along an axis, still counts as
/// centred on it or starting at it.
const ORIGIN_SHARE: f64 = 0.01;

/// The least distance, mm, that counts as off the origin whatever the part's size.
const ORIGIN_ABSOLUTE: f64 = 0.05;

/// The least volume two parts may share, mm³, before they are reported as in each other.
const INTERFERENCE: f64 = 0.01;

/// The most pairs of parts checked for interference in one review.
const PAIRS: usize = 400;

/// One thing the review points out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Finding {
    /// A short fixed name, for `accept`.
    pub rule: &'static str,
    /// An error stops a save; a warning does not.
    pub error: bool,
    pub message: String,
}

impl Finding {
    fn error(rule: &'static str, message: String) -> Self {
        Finding {
            rule,
            error: true,
            message,
        }
    }

    fn warning(rule: &'static str, message: String) -> Self {
        Finding {
            rule,
            error: false,
            message,
        }
    }

    fn json(&self) -> Value {
        json!({ "rule": self.rule, "severity": if self.error { "error" } else { "warning" },
            "message": self.message })
    }
}

/// The findings about the open part.
pub(crate) fn part_findings(session: &Session) -> Result<Vec<Finding>> {
    let part = &session.doc()?.part;
    let mut out = Vec::new();
    for entry in part.timeline() {
        match &entry.status {
            FeatureStatus::Error(e) => out.push(Finding::error(
                "feature_failed",
                format!("{} fails: {e}. Fix or delete it", entry.name),
            )),
            FeatureStatus::Warning(w) => out.push(Finding::warning(
                "feature_warning",
                format!("{}: {w}", entry.name),
            )),
            _ => {}
        }
        if entry.under_defined {
            out.push(Finding::warning(
                "sketch_free",
                format!(
                    "{} can still move: dimension it or tie it to the origin and the planes, \
                     so that it keeps its shape when a value changes",
                    entry.name
                ),
            ));
        }
    }
    let first_sketch = part.features().iter().find_map(|f| match f.kind() {
        FeatureKind::Sketch(s) => Some((f.name().to_owned(), s.plane.clone())),
        _ => None,
    });
    if let Some((name, plane)) = first_sketch
        && !matches!(plane, SketchPlane::Standard(_))
    {
        out.push(Finding::warning(
            "first_sketch_plane",
            format!(
                "{name}, the first sketch, is not on the Front, Top or Right plane: start a part \
                 on a standard plane, so that its faces line up with the part's axes"
            ),
        ));
    }
    let imports: Vec<String> = part
        .features()
        .iter()
        .filter(|f| matches!(f.kind(), FeatureKind::Import(_)))
        .map(|f| f.name().to_owned())
        .collect();
    if !imports.is_empty() {
        out.push(Finding::warning(
            "imported",
            format!(
                "{} brings geometry from a file instead of modelling it: nothing in it can be \
                 edited by its dimensions. Keep it only when the task is to build on that file",
                imports.join(", ")
            ),
        ));
    }
    let Some(body) = part.body() else {
        out.push(Finding::error(
            "no_solid",
            "the part has no solid: sketch, then extrude or revolve".to_owned(),
        ));
        return Ok(out);
    };
    if body.solids.len() > 1 {
        out.push(Finding::warning(
            "bodies",
            format!(
                "the part is {} separate solids: a part is one piece; make each piece a part and \
                 put them together in an assembly with mates",
                body.solids.len()
            ),
        ));
    }
    if let Some((lo, hi)) = geometry::bounds(&session.kernel, &body.shapes()) {
        let axes = [("X", lo.x, hi.x), ("Y", lo.y, hi.y), ("Z", lo.z, hi.z)];
        let off: Vec<String> = axes
            .iter()
            .filter(|(_, lo, hi)| !on_origin(*lo, *hi))
            .map(|(axis, lo, hi)| {
                format!("{axis} from {} to {}", args::round(*lo), args::round(*hi))
            })
            .collect();
        if !off.is_empty() {
            out.push(Finding::warning(
                "origin",
                format!(
                    "the part is off the origin ({}): centre it on the origin, or start it there, \
                     along each axis, with the sketch tied to the origin, so that it mirrors, \
                     patterns and mates cleanly",
                    off.join(", ")
                ),
            ));
        }
    }
    Ok(out)
}

/// Whether the extent `lo..hi` along an axis is centred on the origin or starts or ends at it.
fn on_origin(lo: f64, hi: f64) -> bool {
    let tolerance = (ORIGIN_SHARE * (hi - lo).abs()).max(ORIGIN_ABSOLUTE);
    ((lo + hi) / 2.0).abs() <= tolerance || lo.abs() <= tolerance || hi.abs() <= tolerance
}

/// The findings about the open assembly; with `interference`, parts in each other too
/// (a boolean per pair of parts whose boxes meet).
pub(crate) fn assembly_findings(session: &mut Session, interference: bool) -> Result<Vec<Finding>> {
    let solution = crate::assembling::solve(session)?;
    let doc = session.assembly.as_ref().ok_or("no assembly is open")?;
    let assembly = &doc.file.assembly;
    let name = |id: ComponentId| {
        assembly
            .component(id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| id.0.to_string())
    };
    let mut out = Vec::new();
    for c in &assembly.components {
        if !doc.loaded.contains_key(&c.id) {
            out.push(Finding::error(
                "missing_file",
                format!("{}: its file {} could not be read", c.name, c.path),
            ));
        }
    }
    let fixed: Vec<&oxyde_assembly::Component> =
        assembly.components.iter().filter(|c| c.fixed).collect();
    match fixed.as_slice() {
        [] if !assembly.components.is_empty() => out.push(Finding::error(
            "no_ground",
            "no component is fixed: fix the first one (the base part) at the origin and mate the \
             others to it"
                .to_owned(),
        )),
        [] => {}
        [ground, rest @ ..] => {
            if ground.placement != Placement::IDENTITY {
                out.push(Finding::warning(
                    "ground_origin",
                    format!(
                        "{}, the fixed component, is not at the assembly's origin: place the base \
                         part there, unturned, so that the assembly's planes are the part's",
                        ground.name
                    ),
                ));
            }
            if !rest.is_empty() {
                let names: Vec<&str> = rest.iter().map(|c| c.name.as_str()).collect();
                out.push(Finding::warning(
                    "extra_fixed",
                    format!(
                        "{} {} fixed where {} placed instead of mated: mate them to the parts they \
                         sit on, so that they follow when those change",
                        names.join(", "),
                        if names.len() == 1 { "is" } else { "are" },
                        if names.len() == 1 {
                            "it was"
                        } else {
                            "they were"
                        }
                    ),
                ));
            }
        }
    }
    // Every component that is not fixed is held by at least one mate.
    for c in assembly.components.iter().filter(|c| !c.fixed) {
        let mated = assembly
            .mates
            .iter()
            .any(|m| m.a.component == c.id || m.b.component == c.id);
        if !mated {
            out.push(Finding::error(
                "unmated",
                format!(
                    "{} is held by nothing but where it was put: mate it (add_mate) to the parts \
                     it touches, faces coincident, axes concentric",
                    c.name
                ),
            ));
        }
    }
    for (id, status) in &solution.mates {
        if let MateStatus::Error(e) = status {
            let mate = assembly
                .mate(*id)
                .map(|m| m.name.clone())
                .unwrap_or_default();
            out.push(Finding::error(
                "mate_error",
                format!("{mate} cannot be met: {e}"),
            ));
        }
    }
    let free: Vec<String> = solution
        .freedom
        .iter()
        .filter(|f| f.degrees > 0)
        .map(|f| format!("{} ({})", name(f.component), f.degrees))
        .collect();
    if !free.is_empty() {
        out.push(Finding::warning(
            "free",
            format!(
                "these can still move, with the degrees of freedom they have left: {}. Right for a \
                 part meant to move (a wheel's turn, a slide); otherwise add the mate that holds it",
                free.join(", ")
            ),
        ));
    }
    if interference {
        out.extend(interferences(session)?);
    }
    Ok(out)
}

/// The pairs of visible parts that share volume, placed as the assembly places them.
fn interferences(session: &mut Session) -> Result<Vec<Finding>> {
    let doc = session.assembly.as_ref().ok_or("no assembly is open")?;
    let kernel = &mut session.kernel;
    // Every visible part's solids, placed, with their box.
    let mut placed: Vec<(String, ShapeHandle, oxyde_geom::Point3, oxyde_geom::Point3)> = Vec::new();
    let mut made: Vec<ShapeHandle> = Vec::new();
    for (part, placement, _, name) in doc.leaves() {
        let Some(body) = part.part.body() else {
            continue;
        };
        for shape in body.shapes() {
            let Ok(copy) = kernel.transform(shape, &placement.transform()) else {
                continue;
            };
            made.push(copy.shape);
            if let Ok((lo, hi)) = kernel.bounds(copy.shape) {
                placed.push((name.clone(), copy.shape, lo, hi));
            }
        }
    }
    let mut out = Vec::new();
    let mut shared: BTreeMap<(String, String), f64> = BTreeMap::new();
    let mut checked = 0;
    'pairs: for (i, (na, a, alo, ahi)) in placed.iter().enumerate() {
        for (nb, b, blo, bhi) in placed.iter().skip(i + 1) {
            let apart = ahi.x < blo.x
                || bhi.x < alo.x
                || ahi.y < blo.y
                || bhi.y < alo.y
                || ahi.z < blo.z
                || bhi.z < alo.z;
            if apart {
                continue;
            }
            if checked == PAIRS {
                out.push(Finding::warning(
                    "interference_unchecked",
                    format!("only the first {PAIRS} pairs of parts whose boxes meet were checked for interference"),
                ));
                break 'pairs;
            }
            checked += 1;
            let Ok(common) = kernel.boolean(BooleanOp::Common, *a, *b) else {
                continue;
            };
            let volume = kernel.volume(common.shape).unwrap_or(0.0);
            kernel.release(common.shape);
            if volume > INTERFERENCE {
                let key = if na <= nb {
                    (na.clone(), nb.clone())
                } else {
                    (nb.clone(), na.clone())
                };
                *shared.entry(key).or_insert(0.0) += volume;
            }
        }
    }
    for shape in made {
        kernel.release(shape);
    }
    for ((a, b), volume) in shared {
        out.push(Finding::error(
            "interference",
            format!(
                "{a} and {b} are in each other ({} mm³ shared): move them apart or fix the mates \
                 that put them there",
                args::round(volume)
            ),
        ));
    }
    Ok(out)
}

/// The findings as JSON, errors first.
pub(crate) fn findings_json(findings: &[Finding]) -> Value {
    let mut sorted: Vec<&Finding> = findings.iter().collect();
    sorted.sort_by_key(|f| !f.error);
    Value::Array(sorted.iter().map(|f| f.json()).collect())
}

/// What `accept` (`{"rule": "why", …}`) lets through, or why it is not enough: every error
/// left must be accepted with a reason.
pub(crate) fn gate(findings: &[Finding], args: &Value) -> Result<Vec<Value>> {
    let accepted: BTreeMap<String, String> = match args::opt(args, "accept") {
        None => BTreeMap::new(),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(rule, why)| {
                why.as_str()
                    .map(str::trim)
                    .filter(|w| !w.is_empty())
                    .map(|w| (rule.clone(), w.to_owned()))
                    .ok_or_else(|| format!("accept.{rule}: say why it is right as it is"))
            })
            .collect::<Result<_>>()?,
        Some(_) => return Err("accept: {\"rule\": \"why it is right as it is\"}".to_owned()),
    };
    let blocking: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.error && !accepted.contains_key(f.rule))
        .collect();
    if !blocking.is_empty() {
        let list: Vec<String> = blocking
            .iter()
            .map(|f| format!("[{}] {}", f.rule, f.message))
            .collect();
        return Err(format!(
            "not saved: {}. Fix these, or, when one is right as it is, pass accept: {{\"rule\": \
             \"why\"}}",
            list.join("; ")
        ));
    }
    Ok(findings
        .iter()
        .filter(|f| f.error)
        .filter_map(|f| {
            accepted
                .get(f.rule)
                .map(|why| json!({ "rule": f.rule, "message": f.message, "accepted": why }))
        })
        .collect())
}

/// `review`: the part's or the assembly's findings (the assembly's with interference).
pub(crate) fn review(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let target = args::opt_str(args, "target")?.unwrap_or(if session.assembly.is_some() {
        "assembly"
    } else {
        "part"
    });
    let findings = match target {
        "part" => part_findings(session)?,
        "assembly" => assembly_findings(session, true)?,
        other => return Err(format!("target: \"part\" or \"assembly\", not {other:?}")),
    };
    let errors = findings.iter().filter(|f| f.error).count();
    Ok(ToolOutput::json(&json!({
        "target": target,
        "ok": errors == 0,
        "errors": errors,
        "warnings": findings.len() - errors,
        "findings": findings_json(&findings),
    })))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::session::Session;

    fn call(session: &mut Session, name: &str, args: Value) -> Value {
        let out =
            crate::tools::call(session, name, &args).unwrap_or_else(|e| panic!("{name}: {e}"));
        serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
    }

    fn refused(session: &mut Session, name: &str, args: Value) -> String {
        crate::tools::call(session, name, &args)
            .err()
            .unwrap_or_else(|| panic!("{name} was not refused"))
    }

    fn rules(review: &Value) -> Vec<String> {
        review["findings"]
            .as_array()
            .or_else(|| review.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|f| f["rule"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("oxyde-mcp-review-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A 20 × 10 plate centred on the origin, 6 thick through the Front plane.
    fn plate(session: &mut Session) {
        call(
            session,
            "extrude",
            json!({ "sketch": { "plane": "front", "items": [{ "type": "rect", "center": [0, 0], "size": [20, 10] }] },
                    "end": "mid_plane", "depth": 6 }),
        );
    }

    #[test]
    fn a_part_is_saved_only_when_it_is_a_usable_solid() {
        let dir = folder("part");
        let mut session = Session::new();
        let path = dir.join("Part.oxyprt").display().to_string();
        call(&mut session, "new_part", json!({ "path": path }));
        assert!(refused(&mut session, "save_part", json!({})).contains("no_solid"));

        // Off the origin along X and Y, not along Z, where it starts at the Front plane.
        call(
            &mut session,
            "extrude",
            json!({ "sketch": { "plane": "front", "items": [{ "type": "rect", "center": [50, 50], "size": [20, 10] }] },
                    "depth": 5 }),
        );
        let review = call(&mut session, "review", json!({}));
        assert_eq!(review["ok"], true, "{review}");
        assert_eq!(rules(&review), ["origin"], "{review}");
        let message = review["findings"][0]["message"].as_str().unwrap();
        assert!(
            message.contains("X from 40 to 60") && !message.contains("Z from"),
            "{message}"
        );
        let saved = call(&mut session, "save_part", json!({}));
        assert_eq!(rules(&saved["review"]), ["origin"], "{saved}");

        // Centred on the origin: nothing to say.
        call(&mut session, "new_part", json!({ "path": path }));
        plate(&mut session);
        let info = call(&mut session, "part_info", json!({}));
        assert!(rules(&info["review"]).is_empty(), "{info}");

        // A failed feature stops the save, unless accepted with a reason.
        call(
            &mut session,
            "fillet",
            json!({ "edges": { "curve": "line" }, "radius": 50 }),
        );
        let review = call(&mut session, "review", json!({}));
        assert_eq!(review["ok"], false, "{review}");
        assert!(
            rules(&review).contains(&"feature_failed".to_owned()),
            "{review}"
        );
        assert!(refused(&mut session, "save_part", json!({})).contains("feature_failed"));
        assert!(
            refused(
                &mut session,
                "save_part",
                json!({ "accept": { "feature_failed": " " } })
            )
            .contains("say why")
        );
        let saved = call(
            &mut session,
            "save_part",
            json!({ "accept": { "feature_failed": "kept to fix in the window" } }),
        );
        assert_eq!(saved["accepted"][0]["rule"], "feature_failed", "{saved}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_assembly_is_saved_only_with_its_parts_mated_and_apart() {
        let dir = folder("assembly");
        let mut session = Session::new();
        let part = dir.join("Plate.oxyprt").display().to_string();
        call(&mut session, "new_part", json!({ "path": part }));
        plate(&mut session);
        call(&mut session, "save_part", json!({}));

        let path = dir.join("Stack.oxyasm").display().to_string();
        call(&mut session, "new_assembly", json!({ "path": path }));
        call(
            &mut session,
            "add_component",
            json!({ "file": "Plate.oxyprt", "fixed": true }),
        );
        call(
            &mut session,
            "add_component",
            json!({ "file": "Plate.oxyprt", "position": [0, 0, 30] }),
        );
        // The second plate is held by nothing.
        let info = call(&mut session, "assembly_info", json!({}));
        assert!(
            rules(&info["review"]).contains(&"unmated".to_owned()),
            "{info}"
        );
        assert!(refused(&mut session, "save_assembly", json!({})).contains("unmated"));

        // Mated 20 mm above the first: saved, with what can still move.
        call(
            &mut session,
            "add_mate",
            json!({ "kind": "distance", "value": 20,
                    "a": { "component": "Plate<1>", "plane": "front" },
                    "b": { "component": "Plate<2>", "plane": "front" } }),
        );
        let saved = call(&mut session, "save_assembly", json!({}));
        let found = rules(&saved["review"]);
        assert!(
            !found.contains(&"unmated".to_owned()) && !found.contains(&"interference".to_owned()),
            "{saved}"
        );

        // A third plate mated onto the first one's place is inside it.
        call(
            &mut session,
            "add_component",
            json!({ "file": "Plate.oxyprt" }),
        );
        call(
            &mut session,
            "add_mate",
            json!({ "kind": "coincident",
                    "a": { "component": "Plate<1>", "plane": "front" },
                    "b": { "component": "Plate<3>", "plane": "front" } }),
        );
        let review = call(&mut session, "review", json!({ "target": "assembly" }));
        assert!(
            rules(&review).contains(&"interference".to_owned()),
            "{review}"
        );
        let message = review["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["rule"] == "interference")
            .unwrap()["message"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            message.contains("Plate<1>") && message.contains("Plate<3>"),
            "{message}"
        );
        assert!(refused(&mut session, "save_assembly", json!({})).contains("interference"));

        // Fixing a second component instead of mating it is pointed out.
        call(
            &mut session,
            "remove_component",
            json!({ "component": "Plate<3>" }),
        );
        call(
            &mut session,
            "place_component",
            json!({ "component": "Plate<2>", "fixed": true }),
        );
        let review = call(&mut session, "review", json!({}));
        assert!(
            rules(&review).contains(&"extra_fixed".to_owned()),
            "{review}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
