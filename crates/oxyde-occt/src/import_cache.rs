//! A cache of STEP imports, so that a part made of an imported STEP file opens without
//! reading the STEP again. OpenCASCADE reads STEP slowly and one file at a time (its STEP
//! code keeps global state, so the shim holds a lock around it), which made an assembly of
//! a few hundred imported parts take tens of seconds to open. Each import's result, its shape
//! in OpenCASCADE's binary BRep format with the colours and material the file gave it, is
//! kept in a folder of the application's choosing ([`set_folder`]), named after a hash of
//! the STEP bytes, the OpenCASCADE version and this cache's format; a binary BRep reads many
//! times faster than the STEP it came from, on every core at once. The faces of a shape read
//! back come in the order they were written, so names that point at faces by their position
//! (an imported face's) find the same faces.
//!
//! Nothing here is a document: an entry that cannot be read is read as a miss and the STEP
//! is imported again, and the folder is kept under a size by removing the entries used
//! longest ago.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use oxyde_kernel::{StepColor, StepColors, StepMaterial};

/// The format of an entry: a new one makes every older entry a miss.
const FORMAT: &str = "oxyde-import-cache 1";

/// The folder's largest size, bytes: past it, the entries used longest ago go until it is
/// back under [`KEEP`].
const LIMIT: u64 = 4 << 30;
const KEEP: u64 = 3 << 30;

static FOLDER: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Where imports are cached, for every kernel of the process; `None` turns the cache off.
pub fn set_folder(folder: Option<PathBuf>) {
    if let Ok(mut f) = FOLDER.write() {
        *f = folder;
    }
}

/// Where an application keeps the cache: `OXYDE_IMPORT_CACHE` when it is set (a folder, or
/// `off`), else the user's cache folder (`~/Library/Caches/Oxyde/imports` on macOS,
/// `%LOCALAPPDATA%\Oxyde\cache\imports` on Windows, `$XDG_CACHE_HOME/oxyde/imports` or
/// `~/.cache/oxyde/imports` elsewhere).
pub fn default_folder() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os("OXYDE_IMPORT_CACHE") {
        return (chosen != "off" && !chosen.is_empty()).then(|| PathBuf::from(chosen));
    }
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Oxyde").join("cache"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Caches/Oxyde"))
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
            .map(|d| d.join("oxyde"))
    };
    base.map(|b| b.join("imports"))
}

/// The folder imports are cached in, when the cache is on.
pub fn folder() -> Option<PathBuf> {
    FOLDER.read().ok().and_then(|f| f.clone())
}

/// A cached import: the shape's binary BRep, and what the STEP file said of it.
pub(crate) struct Entry {
    pub brep: Vec<u8>,
    pub colors: StepColors,
    pub material: Option<StepMaterial>,
}

/// The entry's file for the STEP bytes `data`, when the cache is on.
pub(crate) fn path_for(data: &[u8]) -> Option<PathBuf> {
    let folder = folder()?;
    let version = crate::ffi::occt_version();
    let mut key = fnv1a128(data);
    key ^= fnv1a128(format!("{FORMAT} {version} {}", data.len()).as_bytes()).rotate_left(1);
    Some(folder.join(format!("{key:032x}.oxyimport")))
}

/// The 128-bit FNV-1a hash, as `oxyde_format::results::content_hash` makes it.
fn fnv1a128(bytes: &[u8]) -> u128 {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u128::from(*byte)).wrapping_mul(PRIME)
    })
}

/// The entry at `path`, or `None` when there is none or it cannot be read.
pub(crate) fn load(path: &Path) -> Option<Entry> {
    let bytes = std::fs::read(path).ok()?;
    let entry = decode(&bytes);
    if entry.is_none() {
        // A damaged entry is written again by the import that follows.
        let _ = std::fs::remove_file(path);
    } else if let Ok(file) = std::fs::File::options().write(true).open(path) {
        // Used now: the last to go when the folder is pruned.
        let _ = file.set_modified(std::time::SystemTime::now());
    }
    entry
}

/// Keeps `entry` at `path`, through a temporary file renamed over it; failures are ignored,
/// the next open imports the STEP again.
pub(crate) fn store(path: &Path, entry: &Entry) {
    let Some(folder) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let temporary = path.with_extension(format!("tmp{}", std::process::id()));
    let written = std::fs::File::create(&temporary)
        .and_then(|mut f| f.write_all(&encode(entry)).and_then(|()| f.sync_all()));
    if written.is_err() || std::fs::rename(&temporary, path).is_err() {
        let _ = std::fs::remove_file(&temporary);
        return;
    }
    prune(folder);
}

/// Removes the entries used longest ago while the folder is over [`LIMIT`].
fn prune(folder: &Path) {
    let Ok(read) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<(std::time::SystemTime, u64, PathBuf)> = read
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "oxyimport"))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    let mut total: u64 = entries.iter().map(|e| e.1).sum();
    if total <= LIMIT {
        return;
    }
    entries.sort_by_key(|e| e.0);
    for (_, size, path) in entries {
        if total <= KEEP {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

/// An entry as bytes: the format line, the colours and the material as lines of text, the
/// BRep's length, then the BRep.
fn encode(entry: &Entry) -> Vec<u8> {
    let colour = |c: &Option<StepColor>| match c {
        Some(c) => format!(
            "{} {} {} {}",
            c.rgb[0],
            c.rgb[1],
            c.rgb[2],
            c.transparency.to_bits()
        ),
        None => "-".to_owned(),
    };
    let escape = |s: &str| s.replace('\\', "\\\\").replace('\n', "\\n");
    let mut text = format!("{FORMAT}\nsolids {}\n", entry.colors.solids.len());
    for c in &entry.colors.solids {
        text.push_str(&colour(c));
        text.push('\n');
    }
    text.push_str(&format!("faces {}\n", entry.colors.faces.len()));
    for c in &entry.colors.faces {
        text.push_str(&colour(c));
        text.push('\n');
    }
    match &entry.material {
        Some(m) => text.push_str(&format!(
            "material\n{}\n{}\n{}\n",
            escape(&m.name),
            escape(&m.description),
            m.density.to_bits()
        )),
        None => text.push_str("no material\n"),
    }
    text.push_str(&format!("brep {}\n", entry.brep.len()));
    let mut out = text.into_bytes();
    out.extend_from_slice(&entry.brep);
    out
}

/// An entry from its bytes; `None` for anything else.
fn decode(bytes: &[u8]) -> Option<Entry> {
    let mut rest = bytes;
    let mut line = || -> Option<&str> {
        let end = rest.iter().position(|&b| b == b'\n')?;
        let (head, tail) = rest.split_at(end);
        rest = tail.get(1..)?;
        std::str::from_utf8(head).ok()
    };
    if line()? != FORMAT {
        return None;
    }
    let colour = |text: &str| -> Option<Option<StepColor>> {
        if text == "-" {
            return Some(None);
        }
        let mut parts = text.split(' ');
        let mut byte = || parts.next()?.parse::<u8>().ok();
        let rgb = [byte()?, byte()?, byte()?];
        let transparency = f64::from_bits(text.split(' ').nth(3)?.parse::<u64>().ok()?);
        Some(Some(StepColor { rgb, transparency }))
    };
    let count = |text: &str, word: &str| -> Option<usize> {
        text.strip_prefix(word)?.strip_prefix(' ')?.parse().ok()
    };
    let solids = count(line()?, "solids")?;
    let mut colors = StepColors::default();
    for _ in 0..solids {
        colors.solids.push(colour(line()?)?);
    }
    let faces = count(line()?, "faces")?;
    for _ in 0..faces {
        colors.faces.push(colour(line()?)?);
    }
    let unescape = |s: &str| {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some(other) => out.push(other),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out
    };
    let material = match line()? {
        "material" => {
            let name = unescape(line()?);
            let description = unescape(line()?);
            let density = f64::from_bits(line()?.parse().ok()?);
            Some(StepMaterial {
                name,
                description,
                density,
            })
        }
        "no material" => None,
        _ => return None,
    };
    let length = count(line()?, "brep")?;
    (rest.len() == length).then(|| Entry {
        brep: rest.to_vec(),
        colors,
        material,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_reads_back_as_it_was_written() {
        let entry = Entry {
            brep: vec![0, 1, 2, 255, b'\n', 7],
            colors: StepColors {
                solids: vec![Some(StepColor {
                    rgb: [10, 20, 30],
                    transparency: 0.25,
                })],
                faces: vec![
                    None,
                    Some(StepColor {
                        rgb: [255, 0, 1],
                        transparency: 0.0,
                    }),
                ],
            },
            material: Some(StepMaterial {
                name: "Steel\\ 1\nline".to_owned(),
                description: String::new(),
                density: 7850.5,
            }),
        };
        let back = decode(&encode(&entry)).unwrap();
        assert_eq!(back.brep, entry.brep);
        assert_eq!(back.colors, entry.colors);
        assert_eq!(back.material, entry.material);
        let none = Entry {
            material: None,
            ..entry
        };
        assert_eq!(decode(&encode(&none)).unwrap().material, None);
    }

    #[test]
    fn anything_else_is_a_miss() {
        assert!(decode(b"").is_none());
        assert!(decode(b"oxyde-import-cache 0\n").is_none());
        let entry = Entry {
            brep: vec![1, 2, 3],
            colors: StepColors::default(),
            material: None,
        };
        let mut bytes = encode(&entry);
        bytes.pop();
        assert!(decode(&bytes).is_none(), "a BRep cut short");
    }
}
