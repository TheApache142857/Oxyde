//! The form tools: freeform bodies made from a control cage, as Fusion 360's Form workspace
//! makes them (`oxyde_geom::form`, the `Form` feature). `form_create` starts one from a
//! primitive, `form_cage` lists its points and faces, `form_edit` moves, scales and turns
//! points, faces and edges of the cage and refines it. Each is one undoable change, rebuilt at
//! once.

use oxyde_geom::form::Cage;
use oxyde_geom::{Point3, Vec3};
use oxyde_model::{FeatureKind, Form};
use serde_json::{Value, json};

use crate::args::{self, Result, Set};
use crate::session::{Session, body_summary, feature_id, status_report};
use crate::tools::ToolOutput;

/// `form_create`: a primitive cage, its centre at `at` (default the origin).
pub(crate) fn create(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let primitive = args::opt_str(args, "primitive")?.unwrap_or("box");
    let segments = |n: u32| -> Result<[u32; 3]> {
        match args::opt(args, "segments") {
            None => Ok([n; 3]),
            Some(Value::Array(list)) => {
                let k = list
                    .iter()
                    .map(|v| {
                        v.as_u64()
                            .filter(|&k| (1..=64).contains(&k))
                            .map(|k| k as u32)
                    })
                    .collect::<Option<Vec<u32>>>()
                    .ok_or("segments: whole numbers from 1 to 64")?;
                match k[..] {
                    [a, b, c] => Ok([a, b, c]),
                    [a, b] => Ok([a, b, b]),
                    [a] => Ok([a; 3]),
                    _ => Err("segments: one, two or three counts".into()),
                }
            }
            Some(v) => {
                let k = v
                    .as_u64()
                    .filter(|&k| (1..=64).contains(&k))
                    .ok_or("segments: a whole number from 1 to 64")?;
                Ok([k as u32; 3])
            }
        }
    };
    let mut cage = match primitive {
        "box" => {
            let size = match args::opt(args, "size") {
                Some(v) => args::vec3(v, "size")?,
                None => Vec3::new(20.0, 20.0, 20.0),
            };
            if !(size.x > 0.0 && size.y > 0.0 && size.z > 0.0) {
                return Err("size: three positive lengths".into());
            }
            Cage::box_cage([size.x, size.y, size.z], segments(2)?)
        }
        "quadball" | "sphere" => {
            let radius = args::opt_f64(args, "radius")?.unwrap_or(10.0);
            positive(radius, "radius")?;
            Cage::quadball(radius, segments(2)?[0])
        }
        "cylinder" => {
            let radius = args::opt_f64(args, "radius")?.unwrap_or(10.0);
            let height = args::opt_f64(args, "height")?.unwrap_or(20.0);
            positive(radius, "radius")?;
            positive(height, "height")?;
            let [around, along, _] = segments(4)?;
            let mut cage = Cage::cylinder(radius, height, around.max(4), along);
            // Centred on its middle, as the other primitives.
            for p in &mut cage.points {
                p.z -= height / 2.0;
            }
            cage
        }
        "torus" => {
            let major = args::opt_f64(args, "major_radius")?.unwrap_or(20.0);
            let minor = args::opt_f64(args, "minor_radius")?.unwrap_or(5.0);
            positive(major, "major_radius")?;
            positive(minor, "minor_radius")?;
            if minor >= major {
                return Err("minor_radius: smaller than major_radius".into());
            }
            let [around, across, _] = segments(8)?;
            Cage::torus(major, minor, around.max(3), across.max(3))
        }
        other => {
            return Err(format!(
                "primitive: \"box\", \"quadball\", \"cylinder\" or \"torus\", not {other:?}"
            ));
        }
    };
    if let Some(at) = args::opt(args, "at") {
        let at = args::point3(at, "at")?;
        let by = at - Point3::new(0.0, 0.0, 0.0);
        let all: Vec<u32> = (0..cage.points.len() as u32).collect();
        cage.move_points(&all, by);
    }
    let name = args::opt_str(args, "name")?.map(str::to_owned);
    let id = session.change(|doc| {
        let id = doc.part.add_feature(FeatureKind::Form(Form { cage }));
        if let Some(name) = &name {
            doc.part.rename(id, name).map_err(|e| e.to_string())?;
        }
        Ok(id)
    })?;
    Ok(ToolOutput::json(&report(session, id)?))
}

/// `form_cage`: the cage's points (id and position) and faces (id and corners), all of them
/// or those within `within` mm of `near`.
pub(crate) fn cage(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let part = &session.doc()?.part;
    let id = feature_id(part, args::get(args, "form")?)?;
    let cage = form_cage(part, id)?;
    let near = match args::opt(args, "near") {
        Some(v) => Some((
            args::point3(v, "near")?,
            args::opt_f64(args, "within")?.unwrap_or(f64::INFINITY),
        )),
        None => None,
    };
    let keep = |p: Point3| near.is_none_or(|(c, r)| (p - c).length() <= r);
    let points: Vec<Value> = cage
        .points
        .iter()
        .enumerate()
        .filter(|(_, p)| keep(**p))
        .map(|(i, p)| json!({ "id": i, "at": args::round3(*p) }))
        .collect();
    let faces: Vec<Value> = cage
        .faces
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.iter()
                .any(|&q| cage.points.get(q as usize).is_some_and(|p| keep(*p)))
        })
        .map(|(i, f)| json!({ "id": i, "points": f }))
        .collect();
    let mut out = json!({
        "form": part.feature(id).map(|f| f.name().to_owned()),
        "point_count": cage.points.len(),
        "face_count": cage.faces.len(),
        "points": points,
        "faces": faces,
    });
    out.set("bounds", bounds(&cage));
    Ok(ToolOutput::json(&out))
}

/// `form_edit`: the cage refined first if asked, then each move in turn.
pub(crate) fn edit(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let part = &session.doc()?.part;
    let id = feature_id(part, args::get(args, "form")?)?;
    let mut cage = form_cage(part, id)?;
    for _ in 0..args::opt(args, "refine").map_or(Ok(0), refinements)? {
        cage.validate().map_err(|e| e.to_string())?;
        cage = cage.subdivide();
    }
    for (k, step) in args::opt(args, "moves")
        .map(args::list)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
    {
        apply(&mut cage, step).map_err(|e| format!("moves[{k}]: {e}"))?;
    }
    session.change(|doc| {
        doc.part
            .replace_feature(id, FeatureKind::Form(Form { cage }))
            .map_err(|e| e.to_string())
    })?;
    Ok(ToolOutput::json(&report(session, id)?))
}

fn refinements(value: &Value) -> Result<u32> {
    match value {
        Value::Bool(b) => Ok(u32::from(*b)),
        v => v
            .as_u64()
            .filter(|&n| n <= 2)
            .map(|n| n as u32)
            .ok_or_else(|| "refine: true, or 0 to 2 times".into()),
    }
}

/// One move: the points it picks, then `translate`, `scale` or `rotate` applied to them.
fn apply(cage: &mut Cage, step: &Value) -> Result<()> {
    let picked = pick(cage, step)?;
    if picked.is_empty() {
        return Err("it picks no point of the cage".into());
    }
    let centre = {
        let n = picked.len() as f64;
        let s = picked
            .iter()
            .filter_map(|&i| cage.points.get(i as usize))
            .fold(Vec3::new(0.0, 0.0, 0.0), |s, &p| {
                s + (p - Point3::new(0.0, 0.0, 0.0))
            });
        Point3::new(s.x / n, s.y / n, s.z / n)
    };
    let mut done = false;
    if let Some(v) = args::opt(step, "translate") {
        cage.move_points(&picked, args::vec3(v, "translate")?);
        done = true;
    }
    if let Some(v) = args::opt(step, "scale") {
        let about = match args::opt(step, "about") {
            Some(a) => args::point3(a, "about")?,
            None => centre,
        };
        let factor = match v {
            Value::Array(_) => args::vec3(v, "scale")?,
            v => {
                let f = args::number(v, "scale")?;
                Vec3::new(f, f, f)
            }
        };
        for p in picked_points(&mut cage.points, &picked) {
            *p = Point3::new(
                about.x + (p.x - about.x) * factor.x,
                about.y + (p.y - about.y) * factor.y,
                about.z + (p.z - about.z) * factor.z,
            );
        }
        done = true;
    }
    if let Some(v) = args::opt(step, "rotate") {
        let axis = args::vec3(args::get(v, "axis")?, "rotate.axis")?;
        let length = axis.length();
        if length.is_nan() || length <= 0.0 {
            return Err("rotate.axis: a direction".into());
        }
        let k = axis * (1.0 / length);
        let angle = args::f64(v, "degrees")?.to_radians();
        let about = match args::opt(v, "about").or_else(|| args::opt(step, "about")) {
            Some(a) => args::point3(a, "about")?,
            None => centre,
        };
        let (s, c) = angle.sin_cos();
        for p in picked_points(&mut cage.points, &picked) {
            let r = *p - about;
            // Rodrigues: r cos θ + (k × r) sin θ + k (k · r)(1 − cos θ).
            let turned = r * c + k.cross(r) * s + k * (k.dot(r) * (1.0 - c));
            *p = about + turned;
        }
        done = true;
    }
    if !done {
        return Err("give translate, scale or rotate".into());
    }
    Ok(())
}

/// The points of `points` whose indices are in `picked` (sorted, each once).
fn picked_points<'a>(
    points: &'a mut [Point3],
    picked: &'a [u32],
) -> impl Iterator<Item = &'a mut Point3> + 'a {
    points
        .iter_mut()
        .enumerate()
        .filter(move |(i, _)| picked.binary_search(&(*i as u32)).is_ok())
        .map(|(_, p)| p)
}

/// The points a move picks: `points`, the corners of `faces`, the ends of `edges`, and those
/// `where` (`{"x"|"y"|"z": {"above": v, "below": v}}`) holds for.
fn pick(cage: &Cage, step: &Value) -> Result<Vec<u32>> {
    let n = cage.points.len() as u32;
    let mut out: Vec<u32> = Vec::new();
    let index = |v: &Value, what: &str| -> Result<u32> {
        v.as_u64()
            .filter(|&i| i < u64::from(u32::MAX))
            .map(|i| i as u32)
            .ok_or_else(|| format!("{what}: point and face ids are whole numbers"))
    };
    for v in args::opt(step, "points")
        .map(args::list)
        .unwrap_or_default()
    {
        let i = index(v, "points")?;
        if i >= n {
            return Err(format!("points: the cage has no point {i}"));
        }
        out.push(i);
    }
    for v in args::opt(step, "faces").map(args::list).unwrap_or_default() {
        let f = index(v, "faces")?;
        let face = cage
            .faces
            .get(f as usize)
            .ok_or_else(|| format!("faces: the cage has no face {f}"))?;
        out.extend(face);
    }
    for v in args::opt(step, "edges").map(args::list).unwrap_or_default() {
        let ends = args::list(v);
        let [a, b] = ends[..] else {
            return Err("edges: each a pair of point ids".into());
        };
        let (a, b) = (index(a, "edges")?, index(b, "edges")?);
        if !cage.edges().contains(&(a.min(b), a.max(b))) {
            return Err(format!(
                "edges: the cage has no edge between points {a} and {b}"
            ));
        }
        out.extend([a, b]);
    }
    if let Some(filter) = args::opt(step, "where") {
        let Value::Object(axes) = filter else {
            return Err("where: {\"x\"|\"y\"|\"z\": {\"above\": v, \"below\": v}}".into());
        };
        let mut tests: Vec<(usize, Option<f64>, Option<f64>)> = Vec::new();
        for (axis, bounds) in axes {
            let k = match axis.as_str() {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                other => return Err(format!("where: x, y or z, not {other:?}")),
            };
            tests.push((
                k,
                args::opt_f64(bounds, "above")?,
                args::opt_f64(bounds, "below")?,
            ));
        }
        for (i, p) in cage.points.iter().enumerate() {
            let c = [p.x, p.y, p.z];
            let holds = tests.iter().all(|&(k, above, below)| {
                c.get(k)
                    .is_some_and(|&v| above.is_none_or(|a| v > a) && below.is_none_or(|b| v < b))
            });
            if holds {
                out.push(i as u32);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

fn positive(value: f64, what: &str) -> Result<()> {
    if value > 0.0 && value.is_finite() {
        Ok(())
    } else {
        Err(format!("{what}: a positive length"))
    }
}

/// The cage of form `id`.
fn form_cage(part: &oxyde_model::Part, id: oxyde_model::FeatureId) -> Result<Cage> {
    match part.feature(id).map(|f| f.kind()) {
        Some(FeatureKind::Form(form)) => Ok(form.cage.clone()),
        Some(_) => Err("that feature is not a form".into()),
        None => Err("no such feature".into()),
    }
}

fn bounds(cage: &Cage) -> Value {
    let (lo, hi) = cage.points.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                [lo[0].min(p.x), lo[1].min(p.y), lo[2].min(p.z)],
                [hi[0].max(p.x), hi[1].max(p.y), hi[2].max(p.z)],
            )
        },
    );
    json!({ "min": lo.map(args::round), "max": hi.map(args::round) })
}

/// How the form built, its cage's size, and the body after it.
fn report(session: &Session, id: oxyde_model::FeatureId) -> Result<Value> {
    let doc = session.doc()?;
    let mut out = status_report(&doc.part, &[id]);
    if let Ok(cage) = form_cage(&doc.part, id) {
        out.set(
            "cage",
            json!({ "points": cage.points.len(), "faces": cage.faces.len(), "bounds": bounds(&cage) }),
        );
    }
    out.set("body", body_summary(&session.kernel, &doc.part));
    Ok(out)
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

    fn volume(out: &Value) -> f64 {
        out["body"]["volume"]
            .as_f64()
            .or_else(|| out["body"]["bodies"][0]["volume"].as_f64())
            .unwrap_or_else(|| panic!("no volume in {out}"))
    }

    #[test]
    fn a_form_is_made_listed_shaped_and_refined() {
        let mut session = Session::new();
        call(&mut session, "new_part", json!({}));
        let made = call(
            &mut session,
            "form_create",
            json!({ "primitive": "quadball", "radius": 10, "segments": 2 }),
        );
        assert_eq!(made["cage"]["faces"], 24, "{made}");
        let ball = volume(&made);
        // A cage of two faces a side sits well outside its smooth surface.
        let sphere = 4.0 / 3.0 * std::f64::consts::PI * 1000.0;
        assert!(ball < sphere && ball > 0.5 * sphere, "{ball}");

        // The cage's points near the top.
        let top = call(
            &mut session,
            "form_cage",
            json!({ "form": "Form1", "near": [0, 0, 10], "within": 1 }),
        );
        let points = top["points"].as_array().unwrap();
        assert_eq!(points.len(), 1, "{top}");
        assert_eq!(top["point_count"], 26);

        // Pulled up, the body grows; refined, it keeps its shape.
        let pulled = call(
            &mut session,
            "form_edit",
            json!({ "form": "Form1", "moves": [
                { "where": { "z": { "above": 5 } }, "translate": [0, 0, 8] }
            ] }),
        );
        let taller = volume(&pulled);
        assert!(taller > ball * 1.2, "{ball} then {taller}");
        let refined = call(
            &mut session,
            "form_edit",
            json!({ "form": "Form1", "refine": true }),
        );
        assert_eq!(refined["cage"]["faces"], 96, "{refined}");
        assert!((volume(&refined) - taller).abs() < 1e-3 * taller);

        // Turned and scaled about the origin: a quarter turn keeps the volume, a scale of 2
        // multiplies it by 8.
        let turned = call(
            &mut session,
            "form_edit",
            json!({ "form": "Form1", "moves": [{ "where": {}, "rotate": { "axis": [1, 0, 0], "degrees": 90, "about": [0, 0, 0] } }] }),
        );
        assert!((volume(&turned) - taller).abs() < 1e-3 * taller);
        let doubled = call(
            &mut session,
            "form_edit",
            json!({ "form": "Form1", "moves": [{ "where": {}, "scale": 2, "about": [0, 0, 0] }] }),
        );
        assert!((volume(&doubled) - 8.0 * taller).abs() < 1e-2 * taller);

        // Each edit is one change.
        call(&mut session, "undo", json!({}));
        let back = call(&mut session, "form_cage", json!({ "form": "Form1" }));
        assert_eq!(back["face_count"], 96);
    }

    #[test]
    fn wrong_arguments_say_what_is_wrong() {
        let mut session = Session::new();
        call(&mut session, "new_part", json!({}));
        let refused = |session: &mut Session, name: &str, args: Value| {
            crate::tools::call(session, name, &args)
                .err()
                .unwrap_or_default()
        };
        assert!(
            refused(
                &mut session,
                "form_create",
                json!({ "primitive": "teapot" })
            )
            .contains("primitive")
        );
        assert!(
            refused(
                &mut session,
                "form_create",
                json!({ "primitive": "torus", "major_radius": 5, "minor_radius": 6 })
            )
            .contains("minor_radius")
        );
        call(
            &mut session,
            "form_create",
            json!({ "size": [10, 20, 30], "segments": [1, 2, 3] }),
        );
        assert!(
            refused(
                &mut session,
                "form_edit",
                json!({ "form": "Form1", "moves": [{ "points": [999], "translate": [1, 0, 0] }] })
            )
            .contains("no point 999")
        );
        assert!(
            refused(
                &mut session,
                "form_edit",
                json!({ "form": "Form1", "moves": [{ "points": [0] }] })
            )
            .contains("translate, scale or rotate")
        );
        assert!(
            refused(&mut session, "form_edit", json!({ "form": "Form1", "moves": [{ "edges": [[0, 999]], "translate": [1, 0, 0] }] }))
                .contains("no edge")
        );
    }
}
