//! The tools: their names, descriptions and input schemas (what `tools/list` answers), and
//! the dispatch of a call to the code that does it ([`crate::modelling`],
//! [`crate::looking`], [`crate::assembling`], [`crate::simulating`]).

use std::path::PathBuf;
use std::sync::OnceLock;

use oxyde_format::Properties;
use oxyde_model::{Appearance, MaterialLibrary};
use serde_json::{Value, json};

use crate::args::Set;
use crate::args::{self, Result};
use crate::session::{Session, body_summary, status_report};
use crate::{assembling, looking, modelling, simulating};

/// What a tool returns: text (JSON, mostly) and pictures.
#[derive(Debug, Clone, Default)]
pub struct ToolOutput {
    pub text: String,
    pub images: Vec<Image>,
}

impl ToolOutput {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            images: Vec::new(),
        }
    }

    pub(crate) fn json(value: &Value) -> Self {
        Self::text(layout(value))
    }
}

/// JSON laid out to be read cheaply: one line per key of the top object, one line per
/// element of a list of objects under it, everything deeper on that line.
fn layout(value: &Value) -> String {
    let compact = |v: &Value| serde_json::to_string(v).unwrap_or_default();
    let Value::Object(map) = value else {
        return compact(value);
    };
    let mut out = String::from("{\n");
    let count = map.len();
    for (k, (key, v)) in map.iter().enumerate() {
        out.push_str(&format!("  {}: ", compact(&Value::String(key.clone()))));
        match v {
            Value::Array(items)
                if items.iter().any(|i| i.is_object() || i.is_array()) && items.len() > 1 =>
            {
                out.push_str("[\n");
                for (j, item) in items.iter().enumerate() {
                    out.push_str("    ");
                    out.push_str(&compact(item));
                    out.push_str(if j + 1 < items.len() { ",\n" } else { "\n" });
                }
                out.push_str("  ]");
            }
            other => out.push_str(&compact(other)),
        }
        out.push_str(if k + 1 < count { ",\n" } else { "\n" });
    }
    out.push('}');
    out
}

/// A PNG picture, and where it was written.
#[derive(Debug, Clone)]
pub struct Image {
    pub png: Vec<u8>,
    pub path: Option<PathBuf>,
}

const SELECTOR: &str = "Selector: a persistent name (\"F2.end\"), an index, or an object whose keys all \
apply: name, index, surface (plane|cylinder|cone|sphere|torus|bspline), curve (line|circle|...), \
normal ([x,y,z] or \"+y\"), axis ([x,y,z] or \"x\"), radius / diameter (value or [min,max]), area / \
length ([min,max]), box ({min,max} on centroid or midpoint), created_by (feature), of_faces (edges of \
those faces), extreme (\"+y\": furthest that way), near ([x,y,z]: closest; with count or within). A \
list is the union.";

const PLANE: &str = "A plane: \"front\" (XY), \"top\" (XZ), \"right\" (YZ), the name of a reference \
plane, {\"face\": selector} for a flat face, or {\"base\": plane, \"offset\": mm} for a new reference \
plane at a distance.";

const AXIS: &str = "An axis or direction: \"x\", \"y\", \"z\", the name of a reference axis, \
{\"edge\": selector} (a straight edge's line or a circular edge's axis) or {\"face\": selector} (a \
round face's axis or a flat face's normal).";

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
        }
    })
}

fn any(description: &str) -> Value {
    json!({ "description": description })
}

fn string(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn number(description: &str) -> Value {
    json!({ "type": "number", "description": description })
}

fn boolean(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}

/// Every tool, as `tools/list` gives them.
pub fn list() -> Vec<Value> {
    let feature = any("A feature, by name (\"Boss-Extrude1\") or id.");
    let operation = json!({ "type": "string", "enum": ["boss", "cut", "intersect", "new_body"],
        "description": "What the swept solid does: boss joins (default), cut removes, intersect keeps \
        the common part, new_body makes a separate body." });
    let bodies = any(
        "Bodies to work on (default: automatic): body names as part_info lists them \
        (\"Body 1\") or {\"feature\": name, \"index\": n}.",
    );
    let views = any(
        "Views: \"iso\", \"front\", \"back\", \"top\", \"bottom\", \"left\", \"right\", or \
        {\"yaw\": deg, \"pitch\": deg}; a list tiles them two per row. Default iso.",
    );
    let size = any("[width, height] of each view in pixels (default [640, 480]).");
    let out = string("Where to write the PNG (default: a temporary file).");
    let target = json!({ "type": "string", "enum": ["part", "reference"],
        "description": "The part being modelled (default) or the reference." });
    vec![
        // ---- Documents ----
        tool(
            "new_part",
            "Starts a new, empty part (the one being modelled). Nothing is written until save_part.",
            json!({ "path": string("Where save_part will write it (.oxyprt)."),
                "part_number": string("properties: part number"),
                "description": string("properties: description") }),
            &[],
        ),
        tool(
            "open_part",
            "Opens a part file (.oxyprt) to continue modelling it.",
            json!({ "path": string("The .oxyprt file.") }),
            &["path"],
        ),
        tool(
            "save_part",
            "Saves the part (to its path, or to a new one), after the review (see review): an \
            error it finds stops the save until it is fixed or accepted with a reason.",
            json!({ "path": string("Where to save (.oxyprt); default the part's own path."),
                "accept": any("Errors the review finds stop the save: {\"rule\": \"why it is right as it is\"} lets one through.") }),
            &[],
        ),
        tool(
            "review",
            "What a careful CAD user would point out before handing the model on. A part: one \
            solid, no failed feature, on the origin, its first sketch on a standard plane, every \
            sketch fully defined, modelled rather than imported. An assembly: one component fixed \
            at the origin, every other held by mates, every mate met, no part in another. Errors \
            stop save_part and save_assembly; warnings are worth fixing too.",
            json!({ "target": json!({ "type": "string", "enum": ["part", "assembly"],
                "description": "Default the assembly when one is open, else the part." }) }),
            &[],
        ),
        tool(
            "part_info",
            "The timeline (every feature, its status and message), the bodies with \
            volume and bounds, and optionally every dimension with its full name and value.",
            json!({ "target": target.clone(), "dimensions": boolean("List the dimensions too.") }),
            &[],
        ),
        tool(
            "undo",
            "Takes back the last change to the part.",
            json!({}),
            &[],
        ),
        tool(
            "set_properties",
            "Sets the part's properties for the bill of materials.",
            json!({ "part_number": string(""), "description": string(""), "revision": string("") }),
            &[],
        ),
        tool(
            "set_appearance",
            "Colours the whole part (or clears its colour).",
            json!({ "color": any("[r, g, b], 0-255; null clears."), "transparency": number("0 opaque to 1 invisible.") }),
            &[],
        ),
        tool(
            "set_material",
            "Gives the part a material from the standard library (its look and density), \
            or removes it.",
            json!({ "name": string("e.g. \"Aluminium 6061-T6\", \"ABS\", \"Acrylic\"; null removes; \"?\" lists them.") }),
            &[],
        ),
        // ---- Sketches and features ----
        tool(
            "sketch",
            "Adds a sketch made of shapes, fully dimensioned from the origin: rect (center or \
            corner, size, optional radius for rounded corners), circle (center, diameter), ellipse (center, \
            radii [a, b], angle of a), slot (start, end, \
            width), polygon (center, sides, radius, angle), polyline (points, closed, fillet; a point may be \
            {at, fillet} or {at, center, cw} for an arc from the previous point), line (start, end, \
            construction for a centerline), arc (center, start, end), point (at), text (text, size: the em in mm, font: a .ttf path or a system font file name such as \"arial\" or \"ariali\", at, angle, slant (degrees of synthetic oblique), spacing (mm added between letters), align left|center|right, valign baseline|middle|bottom|top; the letters' outlines, fixed). Each item may carry \
            \"id\" (a label; the result maps labels to entity ids), \"construction\" and \"position\" \
            (\"free\", \"fixed\"). Points are [x, y] in the sketch plane (Front: x, y; Top: x, -z; Right: \
            -z, y) or [x, y, z] in the model, projected.",
            json!({ "plane": any(PLANE), "items": json!({ "type": "array", "description": "The shapes." }),
                "name": string("Feature name (default Sketch<n>).") }),
            &["plane", "items"],
        ),
        tool(
            "extrude",
            "Extrudes a sketch's closed regions (Boss-Extrude / Cut-Extrude). Bosses go along the \
            sketch normal, cuts into the face, unless reversed.",
            json!({ "sketch": any("The sketch, by name or id, or a sketch spec made on the way."),
                "operation": operation.clone(), "depth": number("mm, for blind and mid_plane."),
                "end": any("\"blind\" (default), \"mid_plane\", \"through_all\", \"through_all_both\", or {\"up_to\": plane}."),
                "reverse": boolean("Go the other way."), "bodies": bodies.clone(), "name": string("Feature name.") }),
            &["sketch"],
        ),
        tool(
            "revolve",
            "Revolves a sketch's closed regions about an axis.",
            json!({ "sketch": any("The sketch, or a sketch spec made on the way."),
                "axis": any("{\"line\": label or entity id of a line in the sketch}, or an axis: x, y, z, a reference axis, an edge or a face."),
                "angle": number("Degrees, default 360."), "operation": operation.clone(),
                "mid_plane": boolean("Half the angle each side."), "reverse": boolean(""),
                "bodies": bodies.clone(), "name": string("") }),
            &["sketch", "axis"],
        ),
        tool(
            "fillet",
            "Rounds edges.",
            json!({ "edges": any(SELECTOR), "radius": number("mm"), "name": string("") }),
            &["edges", "radius"],
        ),
        tool(
            "chamfer",
            "Bevels edges: equal, two distances, or a distance and an angle.",
            json!({ "edges": any(SELECTOR), "distance": number("mm"), "distance2": number("Second distance (mm)."),
                "angle": number("Degrees, with distance."), "flip": boolean("Swap the faces."), "name": string("") }),
            &["edges", "distance"],
        ),
        // ---- Forms ----
        tool(
            "form_create",
            "Starts a freeform body, as Fusion 360's Form does: a control cage of \
            quadrilaterals whose smooth surface (Catmull-Clark) is made a solid, a new body. \
            Shape it with form_edit; form_cage lists its points and faces.",
            json!({ "primitive": json!({ "type": "string", "enum": ["box", "quadball", "cylinder", "torus"],
                    "description": "The starting cage (default box)." }),
                "size": any("box: [x, y, z] mm (default [20, 20, 20])."),
                "radius": number("quadball and cylinder: mm (default 10)."),
                "height": number("cylinder: mm along Z (default 20)."),
                "major_radius": number("torus: mm, the ring (default 20)."),
                "minor_radius": number("torus: mm, the tube (default 5)."),
                "segments": any("Faces along each direction: a count, or [x, y, z] for a box, \
                    [around, along] for a cylinder (around a multiple of 4), [around, across] for a \
                    torus. Default 2 (box, quadball), [4, 4] (cylinder), [8, 8] (torus)."),
                "at": any("[x, y, z] of its centre, mm (default the origin)."),
                "name": string("") }),
            &[],
        ),
        tool(
            "form_cage",
            "A form's control cage: every point (id, position) and face (id, its four point \
            ids), or only those within `within` mm of `near`, and the cage's bounds.",
            json!({ "form": feature.clone(), "near": any("[x, y, z] mm."), "within": number("mm.") }),
            &["form"],
        ),
        tool(
            "form_edit",
            "Shapes a form: `refine` splits every face of the cage in four first (more control, \
            the same shape), then each move in turn picks points and moves, scales or turns \
            them. The surface follows the cage, a little inside it.",
            json!({ "form": feature.clone(),
                "refine": any("true, or 1 or 2 times (default none)."),
                "moves": any("A list of {\"points\": [ids], \"faces\": [ids], \"edges\": [[a, b]], \
                    \"where\": {\"x\"|\"y\"|\"z\": {\"above\": mm, \"below\": mm}} (which points), and \
                    \"translate\": [dx, dy, dz] mm, \"scale\": factor or [fx, fy, fz] (about \"about\", \
                    default the picked points' middle), \"rotate\": {\"axis\": [x, y, z], \"degrees\", \
                    \"about\"}}.") }),
            &["form"],
        ),
        tool(
            "shell",
            "Hollows the part, removing faces (or none for a closed void).",
            json!({ "faces": any(SELECTOR), "thickness": number("mm"), "outward": boolean("Walls outside."), "name": string("") }),
            &["thickness"],
        ),
        tool(
            "linear_pattern",
            "Copies features (extrusions, revolves, sweeps, lofts, holes) along one or two directions.",
            json!({ "features": any("Features to copy (names or ids)."),
                "direction": any(&format!("{{\"axis\", \"spacing\" (mm), \"count\" (with the seed), \"reverse\"}}. {AXIS}")),
                "direction2": any("The same for a second direction."), "name": string("") }),
            &["features", "direction"],
        ),
        tool(
            "circular_pattern",
            "Copies features around an axis.",
            json!({ "features": any("Features to copy."), "axis": any(AXIS), "count": number("Instances, the seed included."),
                "angle": number("Degrees: total with equal spacing (default 360), else between instances."),
                "equal_spacing": boolean("Default true."), "reverse": boolean(""), "name": string("") }),
            &["features", "axis", "count"],
        ),
        tool(
            "mirror",
            "Mirrors features (their tool bodies) or whole bodies through a plane.",
            json!({ "features": any("Features to mirror."), "bodies": bodies.clone(), "plane": any(PLANE), "name": string("") }),
            &["plane"],
        ),
        tool(
            "hole",
            "Hole Wizard: drills holes at points on a flat face (a sketch of points is made on it).",
            json!({ "face": any(SELECTOR), "points": any("[[x, y], ...] in the face's sketch frame, or [x, y, z] model points."),
                "sketch": any("Or an existing sketch of points."),
                "kind": json!({ "type": "string", "enum": ["simple", "counterbore", "countersink"] }),
                "diameter": number("mm"), "depth": number("mm of full diameter; omit for through all."),
                "counter_diameter": number("mm"), "counter_depth": number("mm (counterbore)"),
                "angle": number("Countersink angle, degrees (default 90)."), "reverse": boolean(""),
                "name": string("") }),
            &["diameter"],
        ),
        tool(
            "ref_plane",
            "A reference plane: at \"offset\" mm from \"base\" (a plane or a flat face); or turned by \
            \"angle\" degrees about \"line\" (an edge, an axis) lying in \"base\"; or through \"line\", \
            parallel to \"base\" or \"perpendicular\" to it. Planes through three points or normal to a \
            curve: add_feature with the plane feature's JSON.",
            json!({ "base": any(PLANE), "offset": number("mm"), "line": any(AXIS),
                "angle": number("Degrees about the line; negative turns the other way."),
                "perpendicular": boolean("Through the line, square to the base (default parallel)."),
                "flip": boolean("Other side, other way round, or normal reversed."), "name": string("") }),
            &["base"],
        ),
        tool(
            "ref_axis",
            "A reference axis along an edge or a face's axis, or where two planes meet.",
            json!({ "along": any(AXIS), "planes": any("[plane, plane]"), "name": string("") }),
            &[],
        ),
        tool(
            "loft",
            "Lofts through the closed contours of sketches, in order.",
            json!({ "profiles": any("Sketches, in order (names, ids or specs)."), "operation": operation.clone(),
                "ruled": boolean("Straight between sections."), "bodies": bodies.clone(), "name": string("") }),
            &["profiles"],
        ),
        tool(
            "sweep",
            "Sweeps a sketch's closed regions along the curves of another sketch.",
            json!({ "profile": any("Profile sketch."), "path": any("Path sketch."), "operation": operation.clone(),
                "bodies": bodies.clone(), "name": string("") }),
            &["profile", "path"],
        ),
        tool(
            "combine",
            "Joins, cuts or intersects bodies.",
            json!({ "target": any("The body changed."), "tools": any("Bodies used."),
                "operation": json!({ "type": "string", "enum": ["join", "cut", "intersect"] }),
                "keep_tools": boolean(""), "name": string("") }),
            &["target", "tools", "operation"],
        ),
        tool(
            "add_feature",
            "Adds a feature written as an entry of model.json (docs/FORMAT.md section 3); \
            id and name are given by the part. For what the modelling tools cannot say: use \
            sketch, extrude and the others first, which dimension what they make.",
            json!({ "feature": any("The feature's JSON."), "name": string("") }),
            &["feature"],
        ),
        tool(
            "import_step",
            "Imports the solids of a STEP file into the part (File › Import STEP); the file is kept in the part. \
            Only to build on that file: imported geometry has no dimensions to edit, and the review says so.",
            json!({ "path": string("The .step or .stp file."), "name": string("") }),
            &["path"],
        ),
        tool(
            "get_feature",
            "A feature as model.json writes it.",
            json!({ "feature": feature.clone() }),
            &["feature"],
        ),
        tool(
            "edit_feature",
            "Replaces a feature's definition with JSON as model.json writes it.",
            json!({ "feature": feature.clone(), "definition": any("The new definition.") }),
            &["feature", "definition"],
        ),
        tool(
            "set_dimension",
            "Changes a dimension by full name (\"D1@Sketch1\"): mm, degrees, or a count.",
            json!({ "name": string("Full name."), "value": number("") }),
            &["name", "value"],
        ),
        tool(
            "release_dimension",
            "Makes a dimension or global variable that an assembly's equation drives the \
             part's own again (SolidWorks' Break external reference). The assembly drives it \
             again when it is next opened and saved, unless its equation is deleted there.",
            json!({ "name": string("Full name (\"D1@Sketch1\") or a variable's name.") }),
            &["name"],
        ),
        tool(
            "rename_dimension",
            "Renames a dimension (\"D1@Sketch1\" to \"Width\").",
            json!({ "name": string("Full name."), "new_name": string("") }),
            &["name", "new_name"],
        ),
        tool(
            "set_variable",
            "Adds or changes a global variable (\"Width\" = 120) of the part, or with \
             \"assembly\": true of the open assembly.",
            json!({
                "name": string(""),
                "expression": string("e.g. \"120\" or \"\\\"Depth\\\" / 2\""),
                "assembly": { "type": "boolean", "description": "The open assembly's variable, not the part's." },
            }),
            &["name", "expression"],
        ),
        tool(
            "link_equations",
            "Links the part to an equations file shared with other parts (SolidWorks' \
             \"Link to external file\"): a text file of \"Name\" = expression lines, found \
             relative to the part's folder. `variables` are written into the file first; the \
             part then takes every variable of the file, kept up to date when it is opened. \
             set_variable on a linked variable changes the file. \"file\": null unlinks. \
             With \"assembly\": true, links the open assembly: changing a linked variable \
             there also updates its parts linked to the same file.",
            json!({
                "file": string("e.g. \"Case dimensions.txt\", or null to unlink."),
                "variables": { "type": "object", "description": "e.g. {\"Width\": \"233\", \"Depth\": \"300\"}" },
                "assembly": { "type": "boolean", "description": "Link the open assembly, not the part." },
            }),
            &["file"],
        ),
        tool(
            "set_equation",
            "Drives a dimension by an equation (\"D1@Sketch1\" = \"Width\" * 2). With \
             \"assembly\": true, an equation of the open assembly, as SolidWorks has them: \
             it drives a Distance or Angle mate (\"D1@Distance1\", mm or degrees) or a \
             part's dimension or variable (\"D1@Sketch1@Top panel<1>.Part\", through a \
             sub-assembly \"D1@Sketch1@SSD<1>.Part@SSD holder<1>.Assembly\"), and may read \
             them. A part driven so changes for every instance of it and is saved with \
             save_assembly.",
            json!({
                "dimension": string("Full name."),
                "expression": string(""),
                "assembly": { "type": "boolean", "description": "An equation of the open assembly, not the part." },
            }),
            &["dimension", "expression"],
        ),
        tool(
            "delete_feature",
            "Deletes a feature (refused while others depend on it).",
            json!({ "feature": feature.clone() }),
            &["feature"],
        ),
        tool(
            "suppress_feature",
            "Suppresses or unsuppresses a feature.",
            json!({ "feature": feature.clone(), "suppressed": boolean("Default true.") }),
            &["feature"],
        ),
        tool(
            "rename_feature",
            "Renames a feature.",
            json!({ "feature": feature.clone(), "name": string("") }),
            &["feature", "name"],
        ),
        tool(
            "rollback",
            "Moves the rollback bar above a feature (new features go there), or to the end.",
            json!({ "before": any("A feature, or null for the end.") }),
            &[],
        ),
        // ---- Looking ----
        tool(
            "faces",
            "Lists faces: index, persistent name, surface, area, centroid, normal or axis, radius.",
            json!({ "target": target.clone(), "select": any(SELECTOR), "limit": number("At most this many (default 200).") }),
            &[],
        ),
        tool(
            "edges",
            "Lists edges: index, name, curve, length, ends, direction or centre and radius.",
            json!({ "target": target.clone(), "select": any(SELECTOR), "limit": number("Default 200.") }),
            &[],
        ),
        tool(
            "section",
            "Cuts the solids by a plane and reads the section exactly: outer outlines with their \
            lines and arcs, and the other loops recognised as circles, rectangles, slots and polygons, grouped \
            by size with their centres and grid spacing: what a sketch on that plane needs. Coordinates are \
            the plane's sketch coordinates.",
            json!({ "target": target.clone(), "plane": any("\"front\", \"top\", \"right\" (offset along their normal), or {\"origin\": [x,y,z], \"normal\": [x,y,z]}."),
                "offset": number("mm along the plane's normal."), "detail": boolean("Curves of every loop."),
                "image": boolean("A plot of the section."),
                "region": any("Zoom the plot on {\"min\": [x, y], \"max\": [x, y]} of the plane."),
                "out": out.clone() }),
            &["plane"],
        ),
        tool(
            "probe",
            "A depth gauge: where the solid is along lines through points, parallel to an axis             (the other two coordinates of each point fix the line). Tells a recess from a through             hole, the thickness of a wall, the depth of a pocket.",
            json!({ "target": target.clone(), "points": any("[[x, y, z], ...]"),
                "axis": json!({ "type": "string", "enum": ["x", "y", "z"], "description": "Default y." }) }),
            &["points"],
        ),
        tool(
            "measure",
            "The shortest distance between two faces or edges.",
            json!({ "target": target.clone(), "a": any("{\"face\": selector} or {\"edge\": selector}"), "b": any("The same.") }),
            &["a", "b"],
        ),
        tool(
            "render",
            "A shaded picture of the part, the reference, both overlaid (reference translucent red), or \
            the assembly, from one or more views; faces and edges can be highlighted.",
            json!({ "target": json!({ "type": "string", "enum": ["part", "reference", "both", "assembly"] }),
                "views": views.clone(), "size": size.clone(), "highlight": any("{\"faces\": selector, \"edges\": selector} on the part."),
                "region": any("Zoom on a box: {\"min\": [x, y, z], \"max\": [x, y, z]}."),
                "out": out.clone() }),
            &[],
        ),
        tool(
            "open_reference",
            "Opens a part (.oxyprt) or a STEP file to reproduce, read-only, optionally moved: \
            {\"center\": true} centres its box on the origin (\"xz\" only those axes), {\"translate\": [x,y,z]} and \
            {\"rotation\": ...} (applied first) move it.",
            json!({ "path": string(""), "center": any("true, or the axes to centre (\"xz\")."),
                "translate": any("[x, y, z]"), "rotation": any("A 3x3 matrix or {\"axis\", \"angle\"} steps.") }),
            &["path"],
        ),
        tool(
            "compare",
            "Compares the part with the reference by exact booleans: their volumes, what they share, \
            material too much and too little, a match score (common / union), their boxes; optionally a picture \
            (extra material red, missing blue, the part grey).",
            json!({ "image": boolean(""), "views": views.clone(), "size": size.clone(),
                "method": json!({ "type": "string", "enum": ["auto", "sampling"],
                    "description": "auto: exact booleans, checked; sampling: meshes only, for shapes the booleans choke on." }),
                "region": any("Zoom on a box: {\"min\": [x, y, z], \"max\": [x, y, z]}."), "out": out.clone() }),
            &[],
        ),
        // ---- Assemblies ----
        tool(
            "new_assembly",
            "Starts a new assembly; component paths are kept relative to its folder.",
            json!({ "path": string("The .oxyasm file it will be saved as."), "part_number": string("") }),
            &["path"],
        ),
        tool(
            "open_assembly",
            "Opens an assembly and loads its components.",
            json!({ "path": string("") }),
            &["path"],
        ),
        tool(
            "save_assembly",
            "Saves the assembly after the review (see review, interference included): an error it \
            finds stops the save until it is fixed or accepted with a reason.",
            json!({ "path": string("Default its own path."), "accept": any("Errors the review finds stop the save: {\"rule\": \"why it is right as it is\"} lets one through.") }),
            &[],
        ),
        tool(
            "add_component",
            "Inserts a part or a sub-assembly at a position and rotation. Fix the first one, the \
            base part, at the origin; put the others near where they go, then hold them there \
            with mates (add_mate), not by fixing them.",
            json!({ "file": string("The .oxyprt or .oxyasm (absolute, or relative to the assembly's folder)."),
                "position": any("[x, y, z] of its origin."), "rotation": any("3x3 matrix or {\"axis\", \"angle\"} steps."),
                "fixed": boolean(""), "name": string("Instance name (default file<n>)."),
                "hidden": boolean(""), "color": any("[r, g, b] appearance of the component."),
                "transparency": number("0 opaque to 1 invisible, with color.") }),
            &["file"],
        ),
        tool(
            "place_component",
            "Moves a component, or fixes or floats it. Moving one is for bringing it near before \
            mating it: a component held by no mate is an error in the review.",
            json!({ "component": any("Name or id."), "position": any("[x,y,z]"), "rotation": any(""), "fixed": boolean(""),
                "hidden": boolean(""), "color": any("[r, g, b], or null to clear."), "transparency": number("") }),
            &["component"],
        ),
        tool(
            "remove_component",
            "Removes a component and its mates.",
            json!({ "component": any("") }),
            &["component"],
        ),
        tool(
            "add_mate",
            "Mates two components and solves: coincident, concentric, parallel, perpendicular, \
            distance (mm), angle (degrees). A side is {\"component\", \"face\" | \"edge\": selector in the part's \
            coordinates} or {\"component\", \"plane\" | \"axis\" | \"origin\"}; component 0 or \"assembly\" is the \
            assembly's own planes. On a sub-assembly component, \"path\": [component names or ids inside it] \
            reaches the part whose face or edge is meant.",
            json!({ "kind": json!({ "type": "string", "enum": ["coincident", "concentric", "parallel", "perpendicular", "distance", "angle"] }),
                "a": any(""), "b": any(""), "value": number("mm or degrees"), "aligned": boolean("Normals the same way (default: as they are)."),
                "lock_rotation": boolean("Concentric between two axes only: the parts keep their turn about the axis, so a screw needs this and one coincident mate (default false).") }),
            &["kind", "a", "b"],
        ),
        tool(
            "assembly_info",
            "Components (placement, fixed, file), mates and their status, the volume, what can \
            still move, and the review's findings (but interference, which review checks).",
            json!({}),
            &[],
        ),
        tool(
            "thermal_study",
            "Runs a steady-state thermal study of the open assembly (or the part) with the Simulation \
            tab's engine: meshes the solids, bonds the faces of different bodies found touching (they \
            conduct perfectly), solves, and reports each body's lowest, mean and highest temperature, \
            the heat every load puts in or takes out (W) with the balance, and the temperature at \
            probes and over report faces. Faces with no load are insulated; a study needs a \
            temperature, a convection or a radiation somewhere. Hidden components are left out.",
            json!({
                "target": json!({ "type": "string", "enum": ["part", "assembly"],
                    "description": "Default: the assembly when one is open, else the part." }),
                "name": string("The study's name (default \"Thermal 1\")."),
                "loads": any("[{\"type\", \"faces\", values, \"name\"?}]: \"temperature\" (\"temperature\", \u{b0}C: faces held \
                    at it), \"heat_power\" (\"power\", W in all, shared by area), \"heat_flux\" (\"flux\", W/m\u{b2}), \
                    \"convection\" (\"coefficient\", W/(m\u{b2}\u{b7}K), and \"ambient\", \u{b0}C), \"radiation\" (\"emissivity\" 0 to 1, and \
                    \"ambient\"), \"internal_heat\" (\"power\", W made inside the bodies the faces belong to). \
                    \"faces\": in a part a face selector; in an assembly a list of {\"component\": name or id, \
                    \"face\": selector in the part's own coordinates, \"path\": [components inside a \
                    sub-assembly]}."),
                "mesh": any("{\"mesher\": \"netgen\" (default; the lattice mesher when Netgen is missing or fails) | \
                    \"lattice\", \"quality\": \"high\" (ten-node, default) | \"draft\" (four-node), \"element_size\": mm, or \
                    \"density\": 0 coarse to 1 fine (default 0.5)}. A mesh over 600 000 nodes is refused."),
                "contact_tolerance": number("mm: faces of different bodies closer than this are bonded (default 0.1)."),
                "thermal_materials": any("{name: {\"conductivity\": W/(m\u{b7}K), \"specific_heat\"?, \"expansion\"?}}: values this \
                    study uses instead of the materials' own; name is a material, or a component (\"part\" \
                    for the open part) whose material group is meant."),
                "probes": any("[{\"name\", \"point\": [x, y, z]}]: the temperature at the nearest mesh node."),
                "report": any("[{\"name\", \"faces\"}]: mean (by area), lowest and highest temperature over faces, \
                    named as a load's."),
                "save": boolean("Also write the study into <model>.oxysim next to the saved model (added, or in \
                    place of the study of that name), for the Simulation tab to open and run."),
                "image": boolean("A picture of the temperatures as colour bands."),
                "views": views.clone(), "size": size.clone(), "out": out.clone(),
            }),
            &["loads"],
        ),
        tool(
            "cooling_study",
            "Runs a Cooling study of the open assembly (or the part), the Simulation tab's: air or \
            another fluid flows around the model and carries its heat away while the bodies conduct \
            it (conjugate heat transfer, solved by OpenFOAM, which must be installed). Reports the \
            mesh and how the run went, each body's temperatures, the heat the fluid takes against \
            the heat put in, and for each \"report\" the heat its faces give the fluid and the film \
            that amounts to, W/(m\u{b2}\u{b7}K): heat / (wetted area \u{d7} (the faces' mean temperature \u{2212} \
            the fluid's coming in)), what a thermal_study's convection takes. Touching bodies \
            conduct perfectly; there is no radiation. The case folder is kept and opens in \
            ParaView. A run takes minutes to hours: size it with \"only\": \"mesh\" first.",
            json!({
                "target": json!({ "type": "string", "enum": ["part", "assembly"],
                    "description": "Default: the assembly when one is open, else the part." }),
                "name": string("The study's name (default \"Cooling 1\")."),
                "flow": any("{\"velocity\": [x, y, z] m/s far from the model (default still), \"fluid\": \
                    {\"name\", \"density\" kg/m\u{b3}, \"viscosity\" Pa\u{b7}s} (default air at 20 \u{b0}C), \
                    \"turbulence\": \"laminar\" (default) | \"turbulent\" (k-\u{3c9} SST) with \"intensity\" \
                    (0.05) and \"length\" mm, \"iterations\" (500), \"residual\" (1e-4), \"processes\" \
                    (1; more runs the solver on MPI)}."),
                "cooling": any("{\"temperature\": \u{b0}C of the fluid coming in (20), \"gravity\": [0, -9.81, 0] \
                    for natural convection (default none), \"specific_heat\" (1006), \"conductivity\" \
                    (0.0257), \"expansion\" 1/K (1/293)}: air's by default. Still air needs gravity."),
                "mesh": any("{\"level\": 1 coarse to 7 fine (default 3)}, or {\"cell_size\": mm of the \
                    background cubes, \"surface_level\": times they are halved along the model (1), \
                    \"feature_level\" (the same)}; \"max_cells\" (2 000 000, at most 8 000 000). Two or \
                    three cells across the thinnest gap or wall that matters."),
                "domain": any("{\"min\": [x, y, z], \"max\": [x, y, z]} mm: the box of fluid round the \
                    model (default: twice its size round it, five times downstream or above)."),
                "loads": any("As thermal_study's, without radiation: \"internal_heat\", \"heat_power\", \
                    \"heat_flux\", \"temperature\", and \"convection\" on faces the fluid does not touch."),
                "thermal_materials": any("As thermal_study's."),
                "report": any("[{\"name\", \"faces\"}]: wetted area, mean, lowest and highest \
                    temperature, heat into the fluid (W) and film over the faces, named as a load's."),
                "probes": any("[{\"name\", \"point\": [x, y, z]}]: the temperature of the nearest cell \
                    of the bodies."),
                "case_dir": string("Where the OpenFOAM case is written and kept (default: a folder \
                    in the temporary folder, named after the study)."),
                "only": json!({ "type": "string", "enum": ["case", "mesh", "all"],
                    "description": "case: write the case and stop (no OpenFOAM needed); mesh: mesh \
                    it too and report the cells; default all." }),
                "save": boolean("Also write the study into <model>.oxysim as a cooling study, for the \
                    Simulation tab (before the run)."),
                "image": boolean("A picture of the bodies' surface temperatures as colour bands."),
                "views": views.clone(), "size": size.clone(), "out": out.clone(),
            }),
            &["loads"],
        ),
        tool(
            "export",
            "Writes the part (or the assembly's visible parts) as STEP, STL, OBJ, 3MF or glTF.",
            json!({ "target": json!({ "type": "string", "enum": ["part", "assembly"] }), "out": string("The file; the extension picks the format.") }),
            &["out"],
        ),
    ]
}

/// Whether there is a tool of that name.
pub fn exists(name: &str) -> bool {
    // The names once: the list builds every tool's schema, which a call has no use for.
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            list()
                .iter()
                .filter_map(|t| t["name"].as_str().map(str::to_owned))
                .collect()
        })
        .iter()
        .any(|n| n == name)
}

/// The tools a session offers: in an Oxyde window, all but those that choose or save the
/// document ([`crate::window::DOCUMENT_TOOLS`]).
pub fn list_for(session: &Session) -> Vec<Value> {
    let mut tools = list();
    if session.window {
        tools.retain(|t| {
            !crate::window::DOCUMENT_TOOLS
                .iter()
                .any(|name| t["name"] == *name)
        });
    }
    tools
}

/// Runs tool `name` with `args`. A panic in the engine is caught and reported as the tool's
/// error, so the session survives it.
pub fn call(session: &mut Session, name: &str, args: &Value) -> Result<ToolOutput> {
    if session.window && crate::window::DOCUMENT_TOOLS.contains(&name) {
        return Err(crate::window::DOCUMENT_TOOL_REFUSED.to_owned());
    }
    match oxyde_kernel::catch_panic(|| dispatch(session, name, args)) {
        Ok(result) => result,
        Err(panic) => Err(format!("internal error: {panic}")),
    }
}

fn dispatch(session: &mut Session, name: &str, args: &Value) -> Result<ToolOutput> {
    match name {
        "new_part" => new_part(session, args),
        "open_part" => {
            session.open_part(&args::path(args, "path")?)?;
            part_info(session, &json!({}))
        }
        "save_part" => {
            let path = args::opt_str(args, "path")?.map(PathBuf::from);
            let findings = crate::review::part_findings(session)?;
            let accepted = crate::review::gate(&findings, args)?;
            let saved = session.save_part(path)?;
            let mut out = json!({ "saved": saved.display().to_string(),
                "review": crate::review::findings_json(&findings) });
            if !accepted.is_empty() {
                out.set("accepted", Value::Array(accepted));
            }
            Ok(ToolOutput::json(&out))
        }
        "review" => crate::review::review(session, args),
        "part_info" => part_info(session, args),
        "undo" => {
            session.undo()?;
            let doc = session.doc()?;
            Ok(ToolOutput::json(&json!({ "undone": true,
                "features": doc.part.features().len(), "body": body_summary(&session.kernel, &doc.part) })))
        }
        "set_properties" => {
            let doc = session.doc_mut()?;
            if let Some(v) = args::opt_str(args, "part_number")? {
                doc.properties.part_number = v.to_owned();
            }
            if let Some(v) = args::opt_str(args, "description")? {
                doc.properties.description = v.to_owned();
            }
            if let Some(v) = args::opt_str(args, "revision")? {
                doc.properties.revision = v.to_owned();
            }
            Ok(ToolOutput::json(
                &json!({ "properties": serde_json::to_value(&doc.properties).unwrap_or_default() }),
            ))
        }
        "set_appearance" => {
            let appearance = match args::opt(args, "color") {
                None => None,
                Some(c) => {
                    let p = args::point3(c, "\"color\"")?;
                    let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
                    Some(Appearance {
                        color: [byte(p.x), byte(p.y), byte(p.z)],
                        transparency: args::opt_f64(args, "transparency")?
                            .unwrap_or(0.0)
                            .clamp(0.0, 1.0),
                        texture: None,
                    })
                }
            };
            session.change(|doc| {
                doc.part.appearances_mut().set_part(appearance);
                Ok(())
            })?;
            Ok(ToolOutput::text("ok"))
        }
        "set_material" => {
            let library = MaterialLibrary::standard();
            match args::opt_str(args, "name")? {
                Some("?") => Ok(ToolOutput::json(&json!(
                    library
                        .materials()
                        .iter()
                        .map(|m| format!("{} ({}, {} kg/m3)", m.name, m.category, m.density))
                        .collect::<Vec<_>>()
                ))),
                Some(name) => {
                    let material = library
                        .materials()
                        .iter()
                        .find(|m| m.name.eq_ignore_ascii_case(name))
                        .cloned()
                        .ok_or_else(|| {
                            format!("no material \"{name}\" in the library (\"?\" lists them)")
                        })?;
                    let label = material.name.clone();
                    session.change(|doc| {
                        doc.part.set_material(Some(material));
                        Ok(())
                    })?;
                    Ok(ToolOutput::text(format!("material: {label}")))
                }
                None => {
                    session.change(|doc| {
                        doc.part.set_material(None);
                        Ok(())
                    })?;
                    Ok(ToolOutput::text("material removed"))
                }
            }
        }
        "sketch" => modelling::sketch(session, args),
        "extrude" => modelling::extrude(session, args),
        "revolve" => modelling::revolve(session, args),
        "fillet" => modelling::blend(session, args, false),
        "chamfer" => modelling::blend(session, args, true),
        "shell" => modelling::shell(session, args),
        "form_create" => crate::forming::create(session, args),
        "form_cage" => crate::forming::cage(session, args),
        "form_edit" => crate::forming::edit(session, args),
        "linear_pattern" => modelling::linear_pattern(session, args),
        "circular_pattern" => modelling::circular_pattern(session, args),
        "mirror" => modelling::mirror(session, args),
        "hole" => modelling::hole(session, args),
        "ref_plane" => modelling::ref_plane(session, args),
        "ref_axis" => modelling::ref_axis(session, args),
        "loft" => modelling::loft(session, args),
        "sweep" => modelling::sweep(session, args),
        "combine" => modelling::combine(session, args),
        "add_feature" => modelling::add_feature(session, args),
        "get_feature" => modelling::get_feature(session, args),
        "import_step" => modelling::import_step(session, args),
        "edit_feature" => modelling::edit_feature(session, args),
        "set_dimension" => modelling::set_dimension(session, args),
        "release_dimension" => modelling::release_dimension(session, args),
        "rename_dimension" => modelling::rename_dimension(session, args),
        "set_variable" if args::bool(args, "assembly", false)? => {
            crate::assembly_equations::set_variable(session, args)
        }
        "set_equation" if args::bool(args, "assembly", false)? => {
            crate::assembly_equations::set_equation(session, args)
        }
        "link_equations" if args::bool(args, "assembly", false)? => {
            crate::assembly_equations::link_equations(session, args)
        }
        "set_variable" => modelling::set_variable(session, args),
        "set_equation" => modelling::set_equation(session, args),
        "link_equations" => modelling::link_equations(session, args),
        "delete_feature" => modelling::delete_feature(session, args),
        "suppress_feature" => modelling::suppress_feature(session, args),
        "rename_feature" => modelling::rename_feature(session, args),
        "rollback" => modelling::rollback(session, args),
        "faces" => looking::faces(session, args),
        "edges" => looking::edges(session, args),
        "section" => looking::section(session, args),
        "measure" => looking::measure(session, args),
        "probe" => looking::probe(session, args),
        "render" => looking::render(session, args),
        "open_reference" => looking::open_reference(session, args),
        "compare" => looking::compare(session, args),
        "new_assembly" => assembling::new_assembly(session, args),
        "open_assembly" => assembling::open_assembly(session, args),
        "save_assembly" => assembling::save_assembly(session, args),
        "add_component" => assembling::add_component(session, args),
        "place_component" => assembling::place_component(session, args),
        "remove_component" => assembling::remove_component(session, args),
        "add_mate" => assembling::add_mate(session, args),
        "assembly_info" => assembling::assembly_info(session),
        "thermal_study" => simulating::thermal_study(session, args),
        "cooling_study" => simulating::cooling_study(session, args),
        "export" => looking::export(session, args),
        other => Err(format!("unknown tool \"{other}\"")),
    }
}

fn new_part(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let path = args::opt_str(args, "path")?.map(PathBuf::from);
    let properties = Properties {
        part_number: args::opt_str(args, "part_number")?
            .map(str::to_owned)
            .or_else(|| {
                path.as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
            })
            .unwrap_or_default(),
        description: args::opt_str(args, "description")?.unwrap_or("").to_owned(),
        ..Properties::default()
    };
    session.new_part(path, properties);
    Ok(ToolOutput::text(
        "new part: sketch on \"front\", \"top\" or \"right\" to start",
    ))
}

fn part_info(session: &mut Session, args: &Value) -> Result<ToolOutput> {
    let reference = args::opt_str(args, "target")? == Some("reference");
    let part = if reference {
        &session.reference()?.part
    } else {
        &session.doc()?.part
    };
    let timeline: Vec<Value> = part
        .timeline()
        .into_iter()
        .map(|e| {
            let status = match &e.status {
                oxyde_model::FeatureStatus::Ok => "ok".to_owned(),
                oxyde_model::FeatureStatus::Warning(m) => format!("warning: {m}"),
                oxyde_model::FeatureStatus::Error(m) => format!("error: {m}"),
                oxyde_model::FeatureStatus::Suppressed => "suppressed".to_owned(),
                oxyde_model::FeatureStatus::RolledBack => "rolled back".to_owned(),
                oxyde_model::FeatureStatus::Pending => "pending".to_owned(),
            };
            let mut row =
                json!({ "id": e.id.raw(), "name": e.name, "type": e.type_name, "status": status });
            if let Some(sketch) = part.sketch_result(e.id) {
                row.set("degrees_of_freedom", json!(sketch.degrees_of_freedom));
            }
            row
        })
        .collect();
    let mut out = json!({ "features": timeline, "body": body_summary(&session.kernel, part) });
    if !reference {
        out.set(
            "review",
            crate::review::findings_json(&crate::review::part_findings(session)?),
        );
    }
    // What assemblies drive in the part (SolidWorks' external references).
    if !part.driven_by().is_empty() {
        out.set(
            "driven_by",
            Value::Array(
                part.driven_by()
                    .iter()
                    .map(|d| json!({ "name": d.name, "assembly": d.assembly }))
                    .collect(),
            ),
        );
    }
    if reference {
        out.set(
            "path",
            json!(session.reference()?.path.display().to_string()),
        );
    }
    if let Some(body) = part.body() {
        let names: Vec<Value> = body
            .solids
            .iter()
            .enumerate()
            .map(|(i, s)| {
                json!({ "name": format!("Body {}", i + 1),
                    "made_by": part.feature(s.id.feature).map(|f| f.name().to_owned()),
                    "volume": session.kernel_volume(s.shape) })
            })
            .collect();
        out.set("bodies", Value::Array(names));
    }
    if args::bool(args, "dimensions", false)? {
        out.set("dimensions", Value::Array(
            part.dimensions()
                .into_iter()
                .map(|d| {
                    let mut row = json!({ "name": d.full_name, "value": args::round(d.unit.to_display(d.value)),
                        "unit": d.unit.suffix().trim(), "driven": d.driven });
                    if let Some(assembly) = &d.driven_by {
                        row.set("driven_by", json!(assembly));
                    }
                    row
                })
                .collect(),
        ));
        let globals: Vec<Value> = part
            .definition()
            .equations_text()
            .globals
            .into_iter()
            .map(|g| json!({ "name": g.name, "expression": g.expression }))
            .collect();
        if !globals.is_empty() {
            out.set("variables", Value::Array(globals));
        }
    }
    if !reference && let Some(doc) = &session.part {
        out.set(
            "path",
            json!(doc.path.as_ref().map(|p| p.display().to_string())),
        );
        let problems = status_report(&doc.part, &[]);
        if let Some(p) = problems.get("other_problems") {
            out.set("problems", p.clone());
        }
    }
    Ok(ToolOutput::json(&out))
}

impl Session {
    fn kernel_volume(&self, shape: oxyde_kernel::ShapeHandle) -> f64 {
        use oxyde_kernel::Kernel;
        args::round(self.kernel.volume(shape).unwrap_or(0.0))
    }
}
