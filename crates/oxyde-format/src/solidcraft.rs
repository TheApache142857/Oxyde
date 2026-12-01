//! SolidCraft designs (`.sc`): a model handed to SolidCraft (`tangency-labs/solidcraft`) as a
//! design of its own. The design's timeline is one Import feature that holds the model's STEP
//! text, the way SolidCraft keeps a STEP file it imported (`FeatureKind::Import` in its `doc`
//! crate): the STEP is the B-rep, so the design reopens without the STEP file.
//!
//! The design is plain JSON, which SolidCraft reads from a `.sc` file as it reads its own
//! containers (it tells them apart by the ZIP signature). It is written in format
//! [`FORMAT`], the last of SolidCraft's upgrade steps written out by hand, whose Import
//! feature has every field written here; SolidCraft upgrades a design to its own format when
//! it opens it, and every later format reads an Import of this one as all its bodies.

use std::path::Path;

use serde_json::json;

/// The extension SolidCraft gives its designs.
pub const EXTENSION: &str = "sc";

/// The design format written: `solidcraft/22`.
pub const FORMAT: &str = "solidcraft/22";

/// A model as a SolidCraft design.
#[derive(Debug, Clone, PartialEq)]
pub struct Design<'a> {
    /// The design's name, shown as the document's.
    pub name: &'a str,
    /// The name the Import feature gives as its source file (shown only).
    pub file: &'a str,
    /// The STEP (ISO 10303-21) text of the model's bodies.
    pub step: &'a str,
}

impl Design<'_> {
    /// The design's JSON: units millimetres, no parameters, one Import feature (id 1).
    pub fn to_json(&self) -> String {
        let design = json!({
            "format": FORMAT,
            "name": self.name,
            "units": "mm",
            "params": [],
            "features": [{
                "id": 1,
                "name": "Import1",
                "type": "import",
                "file": self.file,
                "step": self.step,
            }],
            "next_id": 2,
        });
        // A `Value` built from strings and numbers always serializes.
        serde_json::to_string_pretty(&design).unwrap_or_default()
    }

    /// Writes the design to `path`, through a temporary file renamed over it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let temporary = path.with_extension(format!("{EXTENSION}.tmp"));
        std::fs::write(&temporary, self.to_json())?;
        std::fs::rename(&temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_holds_one_import_of_the_step_text() {
        let step = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
        let design = Design {
            name: "Bracket",
            file: "Bracket.step",
            step,
        };
        let value: serde_json::Value = serde_json::from_str(&design.to_json()).unwrap();
        assert_eq!(value["format"], "solidcraft/22");
        assert_eq!(value["name"], "Bracket");
        assert_eq!(value["units"], "mm");
        assert_eq!(value["params"], json!([]));
        assert_eq!(value["next_id"], 2);
        let features = value["features"].as_array().unwrap();
        assert_eq!(features.len(), 1);
        let import = &features[0];
        assert_eq!(import["type"], "import");
        assert_eq!(import["id"], 1);
        assert_eq!(import["file"], "Bracket.step");
        // The STEP text exactly, line breaks and all.
        assert_eq!(import["step"], step);
    }

    #[test]
    fn a_design_is_saved_whole() {
        let dir = std::env::temp_dir().join(format!("oxyde-solidcraft-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Part.sc");
        let design = Design {
            name: "Part",
            file: "Part.step",
            step: "ISO-10303-21;",
        };
        design.save(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), design.to_json());
        assert!(!dir.join("Part.sc.tmp").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
