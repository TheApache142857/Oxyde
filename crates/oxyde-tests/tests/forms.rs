//! Forms through OpenCASCADE: the Bézier patches of a cage (`oxyde_geom::form`) sewn into a
//! solid by `Kernel::solid_from_patches`. The volume the kernel measures is checked against
//! the volume of the patches themselves, worked out by the divergence theorem with Gauss
//! quadrature, which is exact for them: `V = ⅓ Σ ∬ p · (∂u × ∂v) du dv`.

use oxyde_geom::Point3;
use oxyde_geom::form::{Cage, Patch, patch_point};
use oxyde_kernel::{FaceSource, Kernel};
use oxyde_occt::OcctKernel;

/// The derivative of a Bézier patch along `u` (`along_u`) or `v` at `(u, v)`.
fn derivative(p: &Patch, u: f64, v: f64, along_u: bool) -> [f64; 3] {
    let basis = |t: f64| {
        let s = 1.0 - t;
        [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
    };
    // The derivative of the cubic Bernstein basis.
    let dbasis = |t: f64| {
        let s = 1.0 - t;
        [
            -3.0 * s * s,
            3.0 * s * s - 6.0 * s * t,
            6.0 * s * t - 3.0 * t * t,
            3.0 * t * t,
        ]
    };
    let (bu, bv) = if along_u {
        (dbasis(u), basis(v))
    } else {
        (basis(u), dbasis(v))
    };
    let mut out = [0.0; 3];
    for i in 0..4 {
        for j in 0..4 {
            let w = bu[i] * bv[j];
            let q = p[i][j];
            out[0] += w * q.x;
            out[1] += w * q.y;
            out[2] += w * q.z;
        }
    }
    out
}

/// The volume the patches enclose, exactly (five-point Gauss–Legendre on each).
fn patches_volume(patches: &[Patch]) -> f64 {
    let nodes = [
        (0.0, 128.0 / 225.0),
        (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
        (0.906_179_845_938_664, 0.236_926_885_056_189_08),
    ];
    let mut volume = 0.0;
    for p in patches {
        for &(x, wx) in &nodes {
            for &(y, wy) in &nodes {
                let (u, v) = ((x + 1.0) / 2.0, (y + 1.0) / 2.0);
                let q = patch_point(p, u, v);
                let a = derivative(p, u, v, true);
                let b = derivative(p, u, v, false);
                let n = [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                volume += wx * wy / 4.0 * (q.x * n[0] + q.y * n[1] + q.z * n[2]);
            }
        }
    }
    volume / 3.0
}

fn solid_of(kernel: &mut OcctKernel, cage: &Cage) -> (f64, usize, Vec<Vec<FaceSource>>) {
    let patches = cage.surface().unwrap();
    let result = kernel.solid_from_patches(&patches).unwrap();
    let volume = kernel.volume(result.shape).unwrap();
    let faces = kernel.topology(result.shape).unwrap().faces.len();
    let expected = patches_volume(&patches);
    assert!(
        (volume - expected).abs() < 1e-6 * expected.abs(),
        "kernel {volume}, patches {expected}"
    );
    kernel.release(result.shape);
    (volume, faces, result.history.faces)
}

#[test]
fn forms_close_into_solids_of_their_patches_volume() {
    let mut kernel = OcctKernel::new();
    let cases = [
        Cage::box_cage([10.0, 20.0, 30.0], [1, 1, 1]),
        Cage::box_cage([10.0, 20.0, 30.0], [2, 3, 4]),
        Cage::quadball(10.0, 3),
        Cage::cylinder(5.0, 12.0, 8, 3),
        Cage::torus(10.0, 3.0, 12, 8),
    ];
    for cage in &cases {
        let (volume, faces, history) = solid_of(&mut kernel, cage);
        assert!(volume > 0.0);
        // A face per patch, each named after its own patch.
        assert_eq!(faces, 4 * cage.faces.len());
        let mut patches: Vec<u32> = history
            .iter()
            .map(|sources| match sources.as_slice() {
                [FaceSource::Patch(i)] => *i,
                other => panic!("{other:?}"),
            })
            .collect();
        patches.sort_unstable();
        assert_eq!(patches, (0..faces as u32).collect::<Vec<_>>());
    }
}

#[test]
fn a_form_is_a_little_inside_its_cage() {
    let mut kernel = OcctKernel::new();
    // A ball of radius 10: inside the sphere its cage's points are on, and not far inside.
    let (ball, ..) = solid_of(&mut kernel, &Cage::quadball(10.0, 4));
    let sphere = 4.0 / 3.0 * std::f64::consts::PI * 1000.0;
    assert!(ball < sphere && ball > 0.8 * sphere, "{ball} of {sphere}");
    // A ring with a tube of radius 3 round a circle of radius 10. A cubic B-spline through
    // a regular polygon of m points passes (4 + 2 cos(2π/m)) / 6 of the way out at them: with
    // 48 faces round the ring and 24 round the tube, the tube is about 1 % thinner and the
    // ring a little smaller, so the volume is within a few per cent of the torus's.
    let (ring, ..) = solid_of(&mut kernel, &Cage::torus(10.0, 3.0, 48, 24));
    let torus = 2.0 * std::f64::consts::PI.powi(2) * 10.0 * 9.0;
    let tube = (4.0 + 2.0 * (std::f64::consts::TAU / 24.0).cos()) / 6.0;
    assert!(
        ring < torus && ring > 0.97 * tube * tube * torus,
        "{ring} of {torus}"
    );
}

#[test]
fn pulling_a_cage_point_changes_the_solid() {
    let mut kernel = OcctKernel::new();
    let mut cage = Cage::box_cage([10.0, 10.0, 10.0], [2, 2, 2]);
    let (before, ..) = solid_of(&mut kernel, &cage);
    // The middle point of the top.
    let top = cage
        .points
        .iter()
        .position(|p| *p == Point3::new(0.0, 0.0, 5.0))
        .unwrap() as u32;
    cage.move_points(&[top], oxyde_geom::Vec3::new(0.0, 0.0, 6.0));
    let (after, ..) = solid_of(&mut kernel, &cage);
    assert!(after > before * 1.05, "{before} then {after}");
}
