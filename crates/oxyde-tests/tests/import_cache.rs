//! The STEP import cache (`oxyde_occt::import_cache`): an import read back from the cache is
//! the import read from the STEP, face for face, with the same colours and material, and a
//! damaged entry is read as a miss. In a test binary of its own: the cache's folder is the
//! whole process's.

use std::time::Instant;

use oxyde_kernel::Kernel;
use oxyde_occt::OcctKernel;

const CART: &[u8] = include_bytes!("data/cart.step");

/// Each face's area and centroid, in the shape's order.
fn faces(kernel: &OcctKernel, shape: oxyde_kernel::ShapeHandle) -> Vec<(f64, [f64; 3])> {
    kernel
        .topology(shape)
        .unwrap()
        .faces
        .iter()
        .map(|f| (f.area, [f.centroid.x, f.centroid.y, f.centroid.z]))
        .collect()
}

#[test]
fn a_cached_import_is_the_import_face_for_face() {
    let folder = std::env::temp_dir().join(format!("oxyde-import-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut kernel = OcctKernel::new();

    // Without the cache: the reference.
    oxyde_occt::import_cache::set_folder(None);
    let t = Instant::now();
    let plain = kernel.import_step(CART).unwrap();
    let read_step = t.elapsed();
    let expected = faces(&kernel, plain.shape);
    let volume = kernel.volume(plain.shape).unwrap();

    oxyde_occt::import_cache::set_folder(Some(folder.clone()));
    // The first import reads the STEP and keeps it; the second reads the cache.
    let first = kernel.import_step(CART).unwrap();
    let entries: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert_eq!(entries.len(), 1, "one entry kept");
    let t = Instant::now();
    let cached = kernel.import_step(CART).unwrap();
    let read_cache = t.elapsed();
    eprintln!("STEP {read_step:?}, cache {read_cache:?}");
    for import in [&first, &cached] {
        let got = faces(&kernel, import.shape);
        assert_eq!(got.len(), expected.len());
        for ((a, ca), (b, cb)) in got.iter().zip(&expected) {
            assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "area {a} for {b}");
            for k in 0..3 {
                assert!((ca[k] - cb[k]).abs() < 1e-9, "centroid {ca:?} for {cb:?}");
            }
        }
        assert!((kernel.volume(import.shape).unwrap() - volume).abs() < 1e-9 * volume);
        assert_eq!(import.colors, plain.colors);
        assert_eq!(import.material, plain.material);
    }
    assert!(
        read_cache < read_step,
        "the cache {read_cache:?}, the STEP {read_step:?}"
    );

    // A damaged entry is a miss: the STEP is read again and the entry written anew.
    let entry = entries[0].path();
    std::fs::write(&entry, b"oxyde-import-cache 1\nsolids 9\n").unwrap();
    let again = kernel.import_step(CART).unwrap();
    assert_eq!(faces(&kernel, again.shape).len(), expected.len());
    assert!(std::fs::read(&entry).unwrap().len() > 100, "written anew");

    oxyde_occt::import_cache::set_folder(None);
    std::fs::remove_dir_all(&folder).ok();
}
