//! Forms: a control cage of quadrilaterals and the smooth surface it stands for, as Fusion
//! 360's Form workspace models freeform shapes. Points of the cage are moved; the surface
//! follows as the Catmull–Clark limit surface of the cage.
//!
//! The surface is made of bicubic Bézier patches by Loop and Schaefer's approximation of
//! Catmull–Clark surfaces ("Approximating Catmull-Clark Subdivision Surfaces with Bicubic
//! Patches", 2008): the cage is subdivided once, so that every face is a quadrilateral with
//! at most one corner where other than four faces meet, then each face is one patch. Its
//! corners are the cage's limit positions, the points next to them inside the patch are
//! `(n v + 2 (e₁ + e₂) + d) / (n + 5)` of the corner `v` of valence `n`, its two
//! neighbours along the face's edges and the one across, and the points on its edges are
//! the averages of the two inside points beside them. Where four faces meet everywhere,
//! that is the uniform bicubic B-spline surface exactly; near a corner where three, five or
//! more meet it is within a small fraction of the cage's size of the limit surface, and
//! smooth to the eye. A patch's edges are computed once per edge of the cage, so the patches
//! on either side of an edge share it to the bit, and they close into a solid.

// Indices into the cage's own arrays, checked by `Cage::validate`.
#![allow(clippy::indexing_slicing)]

use std::collections::HashMap;
use std::fmt;

use crate::Point3;

/// A form's control cage: points, and the quadrilaterals between them, each listing its
/// corners counter-clockwise seen from outside. A cage is closed: every edge is shared by
/// two faces, which run along it in opposite directions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cage {
    pub points: Vec<Point3>,
    pub faces: Vec<[u32; 4]>,
}

/// A bicubic Bézier patch: its 16 control points, `poles[i][j]` the `i`-th along `u` and
/// the `j`-th along `v`; `u` runs from the face's first corner to its second, `v` from its
/// first to its last, so `∂u × ∂v` points out of the form.
pub type Patch = [[Point3; 4]; 4];

/// Why a cage makes no surface.
#[derive(Debug, Clone, PartialEq)]
pub enum CageError {
    /// It has no face.
    Empty,
    /// A face names a point past the points, or the same point twice.
    BadFace(usize),
    /// A point that is not finite.
    NotFinite(u32),
    /// An edge with one face only: the cage has a hole there.
    Open(u32, u32),
    /// An edge with more than two faces, or two faces running along it the same way.
    Tangled(u32, u32),
    /// A point that is a corner of no face.
    Loose(u32),
}

impl fmt::Display for CageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CageError::Empty => f.write_str("the form has no face"),
            CageError::BadFace(i) => write!(
                f,
                "face {i} of the form names a point twice or a point it does not have"
            ),
            CageError::NotFinite(p) => write!(f, "point {p} of the form is not a finite position"),
            CageError::Open(a, b) => write!(
                f,
                "the form is open along the edge between points {a} and {b}"
            ),
            CageError::Tangled(a, b) => write!(
                f,
                "the faces of the form meet badly along the edge between points {a} and {b}"
            ),
            CageError::Loose(p) => write!(f, "point {p} of the form belongs to no face"),
        }
    }
}

impl std::error::Error for CageError {}

impl Cage {
    /// Checks that the cage is closed and well made: every face has four distinct points of
    /// the cage, every point is finite and on a face, every edge is shared by two faces
    /// running along it in opposite directions.
    pub fn validate(&self) -> Result<(), CageError> {
        if self.faces.is_empty() {
            return Err(CageError::Empty);
        }
        let n = self.points.len() as u32;
        let mut used = vec![false; self.points.len()];
        for (i, f) in self.faces.iter().enumerate() {
            let distinct = (0..4).all(|a| (a + 1..4).all(|b| f[a] != f[b]));
            if !distinct || f.iter().any(|&p| p >= n) {
                return Err(CageError::BadFace(i));
            }
            for &p in f {
                used[p as usize] = true;
            }
        }
        if let Some(p) = used.iter().position(|u| !u) {
            return Err(CageError::Loose(p as u32));
        }
        if let Some(p) = self
            .points
            .iter()
            .position(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()))
        {
            return Err(CageError::NotFinite(p as u32));
        }
        // Each directed edge once, and its reverse once.
        let mut directed: HashMap<(u32, u32), u32> = HashMap::new();
        for f in &self.faces {
            for k in 0..4 {
                *directed.entry((f[k], f[(k + 1) % 4])).or_insert(0) += 1;
            }
        }
        let mut edges: Vec<(u32, u32)> = directed.keys().copied().collect();
        edges.sort_unstable();
        for (a, b) in edges {
            let forward = directed.get(&(a, b)).copied().unwrap_or(0);
            let back = directed.get(&(b, a)).copied().unwrap_or(0);
            if forward > 1 || back > 1 {
                return Err(CageError::Tangled(a.min(b), a.max(b)));
            }
            if back == 0 {
                return Err(CageError::Open(a.min(b), a.max(b)));
            }
        }
        Ok(())
    }

    /// Its edges, each once as (smaller point, larger point), in order.
    pub fn edges(&self) -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = self
            .faces
            .iter()
            .flat_map(|f| (0..4).map(move |k| (f[k].min(f[(k + 1) % 4]), f[k].max(f[(k + 1) % 4]))))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// One Catmull–Clark step: each face into four. The new points are the cage's points
    /// moved (first, in order), then a point on each edge (in [`Cage::edges`] order), then
    /// one in each face; the four faces of face `f` are `4f` to `4f + 3`, at its corners in
    /// order. The cage must be valid.
    pub fn subdivide(&self) -> Cage {
        let edges = self.edges();
        let edge_index: HashMap<(u32, u32), usize> =
            edges.iter().enumerate().map(|(i, &e)| (e, i)).collect();
        let face_points: Vec<Point3> = self
            .faces
            .iter()
            .map(|f| average(f.iter().map(|&p| self.points[p as usize])))
            .collect();
        // The two faces of each edge.
        let mut edge_faces: Vec<Vec<usize>> = vec![Vec::new(); edges.len()];
        for (fi, f) in self.faces.iter().enumerate() {
            for k in 0..4 {
                let key = (f[k].min(f[(k + 1) % 4]), f[k].max(f[(k + 1) % 4]));
                if let Some(&e) = edge_index.get(&key) {
                    edge_faces[e].push(fi);
                }
            }
        }
        let edge_points: Vec<Point3> = edges
            .iter()
            .zip(&edge_faces)
            .map(|(&(a, b), faces)| {
                average(
                    [self.points[a as usize], self.points[b as usize]]
                        .into_iter()
                        .chain(faces.iter().map(|&f| face_points[f])),
                )
            })
            .collect();
        // Around each point: the face points and the edge middles.
        let mut around_faces: Vec<Vec<Point3>> = vec![Vec::new(); self.points.len()];
        let mut around_edges: Vec<Vec<Point3>> = vec![Vec::new(); self.points.len()];
        for (fi, f) in self.faces.iter().enumerate() {
            for &p in f {
                around_faces[p as usize].push(face_points[fi]);
            }
        }
        for &(a, b) in &edges {
            let middle = mid(self.points[a as usize], self.points[b as usize]);
            around_edges[a as usize].push(middle);
            around_edges[b as usize].push(middle);
        }
        let moved: Vec<Point3> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                let n = around_edges[i].len() as f64;
                let q = average(around_faces[i].iter().copied());
                let r = average(around_edges[i].iter().copied());
                Point3::new(
                    (q.x + 2.0 * r.x + (n - 3.0) * p.x) / n,
                    (q.y + 2.0 * r.y + (n - 3.0) * p.y) / n,
                    (q.z + 2.0 * r.z + (n - 3.0) * p.z) / n,
                )
            })
            .collect();
        let vp = self.points.len() as u32;
        let ep = vp + edges.len() as u32;
        let edge_of = |a: u32, b: u32| vp + edge_index[&(a.min(b), a.max(b))] as u32;
        let mut faces = Vec::with_capacity(self.faces.len() * 4);
        for (fi, f) in self.faces.iter().enumerate() {
            let centre = ep + fi as u32;
            for k in 0..4 {
                let (prev, here, next) = (f[(k + 3) % 4], f[k], f[(k + 1) % 4]);
                faces.push([here, edge_of(here, next), centre, edge_of(prev, here)]);
            }
        }
        let mut points = moved;
        points.extend(edge_points);
        points.extend(face_points);
        Cage { points, faces }
    }

    /// The Bézier patches of this cage, one per face, in face order (Loop and Schaefer's;
    /// see the module). The cage must be valid; subdivided once first ([`Cage::surface`]),
    /// each face has at most one corner of valence other than four.
    pub fn patches(&self) -> Vec<Patch> {
        let mut valence = vec![0u32; self.points.len()];
        for (a, b) in self.edges() {
            valence[a as usize] += 1;
            valence[b as usize] += 1;
        }
        let p = |i: u32| self.points[i as usize];
        // The point inside each face next to each of its corners.
        let inside: Vec<[Point3; 4]> = self
            .faces
            .iter()
            .map(|f| {
                std::array::from_fn(|k| {
                    let v = p(f[k]);
                    let (e1, d, e2) = (p(f[(k + 1) % 4]), p(f[(k + 2) % 4]), p(f[(k + 3) % 4]));
                    let n = f64::from(valence[f[k] as usize]);
                    let w = n + 5.0;
                    Point3::new(
                        (n * v.x + 2.0 * (e1.x + e2.x) + d.x) / w,
                        (n * v.y + 2.0 * (e1.y + e2.y) + d.y) / w,
                        (n * v.z + 2.0 * (e1.z + e2.z) + d.z) / w,
                    )
                })
            })
            .collect();
        // The point on each directed edge next to its start: the average of the two inside
        // points beside the edge at that end.
        let mut beside: HashMap<(u32, u32), (Point3, u32)> = HashMap::new();
        let mut add = |key: (u32, u32), q: Point3| {
            let entry = beside.entry(key).or_insert((Point3::new(0.0, 0.0, 0.0), 0));
            entry.0 = Point3::new(entry.0.x + q.x, entry.0.y + q.y, entry.0.z + q.z);
            entry.1 += 1;
        };
        for (f, points) in self.faces.iter().zip(&inside) {
            for k in 0..4 {
                add((f[k], f[(k + 1) % 4]), points[k]);
                add((f[k], f[(k + 3) % 4]), points[k]);
            }
        }
        let edge_point = |a: u32, b: u32| {
            beside.get(&(a, b)).map_or(p(a), |&(sum, count)| {
                let c = f64::from(count.max(1));
                Point3::new(sum.x / c, sum.y / c, sum.z / c)
            })
        };
        // The limit position of each point: the average of its edge points.
        let mut corner_sum: Vec<(Point3, u32)> =
            vec![(Point3::new(0.0, 0.0, 0.0), 0); self.points.len()];
        for (&(a, _), &(sum, count)) in &beside {
            let c = f64::from(count.max(1));
            let e = Point3::new(sum.x / c, sum.y / c, sum.z / c);
            let entry = &mut corner_sum[a as usize];
            entry.0 = Point3::new(entry.0.x + e.x, entry.0.y + e.y, entry.0.z + e.z);
            entry.1 += 1;
        }
        let corner = |a: u32| {
            let (sum, count) = corner_sum[a as usize];
            let c = f64::from(count.max(1));
            Point3::new(sum.x / c, sum.y / c, sum.z / c)
        };
        self.faces
            .iter()
            .zip(&inside)
            .map(|(f, m)| {
                let [c0, c1, c2, c3] = *f;
                [
                    [
                        corner(c0),
                        edge_point(c0, c3),
                        edge_point(c3, c0),
                        corner(c3),
                    ],
                    [edge_point(c0, c1), m[0], m[3], edge_point(c3, c2)],
                    [edge_point(c1, c0), m[1], m[2], edge_point(c2, c3)],
                    [
                        corner(c1),
                        edge_point(c1, c2),
                        edge_point(c2, c1),
                        corner(c2),
                    ],
                ]
            })
            .collect()
    }

    /// The smooth surface of the cage as Bézier patches: the cage checked, subdivided once,
    /// then a patch per face of that (four per face of the cage, at its corners in order).
    pub fn surface(&self) -> Result<Vec<Patch>, CageError> {
        self.validate()?;
        Ok(self.subdivide().patches())
    }

    /// The points of the cage moved by `by`, those named in `points` (past the end: none).
    pub fn move_points(&mut self, points: &[u32], by: crate::Vec3) {
        for &i in points {
            if let Some(p) = self.points.get_mut(i as usize) {
                *p = Point3::new(p.x + by.x, p.y + by.y, p.z + by.z);
            }
        }
    }

    /// A box `size` across centred on the origin, `segments` faces along each axis (at
    /// least one).
    pub fn box_cage(size: [f64; 3], segments: [u32; 3]) -> Cage {
        let s = segments.map(|k| k.max(1));
        let half = size.map(|v| v / 2.0);
        grid_box(s, |[i, j, k]| {
            Point3::new(
                -half[0] + size[0] * f64::from(i) / f64::from(s[0]),
                -half[1] + size[1] * f64::from(j) / f64::from(s[1]),
                -half[2] + size[2] * f64::from(k) / f64::from(s[2]),
            )
        })
    }

    /// A ball of `radius` about the origin from a box of `segments` faces along each edge,
    /// its points pushed out onto the sphere (Fusion's quadball). The surface is a little
    /// inside the sphere, as a smooth surface is inside its cage.
    pub fn quadball(radius: f64, segments: u32) -> Cage {
        let s = segments.max(1);
        grid_box([s, s, s], |ijk| {
            let [x, y, z] = ijk.map(|v| -1.0 + 2.0 * f64::from(v) / f64::from(s));
            let length = (x * x + y * y + z * z).sqrt().max(f64::MIN_POSITIVE);
            Point3::new(
                radius * x / length,
                radius * y / length,
                radius * z / length,
            )
        })
    }

    /// A closed cylinder of `radius` along Z from 0 to `height`, `around` faces round it (a
    /// multiple of four, at least four) and `along` faces up it: a box whose sides are
    /// bent round onto the cylinder and whose ends are stretched onto its disks.
    pub fn cylinder(radius: f64, height: f64, around: u32, along: u32) -> Cage {
        let s = (around.max(4) / 4).max(1);
        let h = along.max(1);
        grid_box([s, s, h], |[i, j, k]| {
            let x = -1.0 + 2.0 * f64::from(i) / f64::from(s);
            let y = -1.0 + 2.0 * f64::from(j) / f64::from(s);
            // The square onto the disk (Fong's elliptical grid mapping), its edge onto the
            // circle.
            let (u, v) = (
                x * (1.0 - y * y / 2.0).sqrt(),
                y * (1.0 - x * x / 2.0).sqrt(),
            );
            Point3::new(radius * u, radius * v, height * f64::from(k) / f64::from(h))
        })
    }

    /// A ring of `major` radius about Z with a tube of `minor` radius, `around` faces round
    /// the ring and `across` round the tube (at least three each).
    pub fn torus(major: f64, minor: f64, around: u32, across: u32) -> Cage {
        let (n, m) = (around.max(3), across.max(3));
        let tau = std::f64::consts::TAU;
        let mut points = Vec::with_capacity((n * m) as usize);
        for i in 0..n {
            let a = tau * f64::from(i) / f64::from(n);
            for j in 0..m {
                let b = tau * f64::from(j) / f64::from(m);
                let r = major + minor * b.cos();
                points.push(Point3::new(r * a.cos(), r * a.sin(), minor * b.sin()));
            }
        }
        let at = |i: u32, j: u32| (i % n) * m + (j % m);
        let faces = (0..n)
            .flat_map(|i| {
                (0..m).map(move |j| [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)])
            })
            .collect();
        Cage { points, faces }
    }
}

/// The closed surface of an `s[0]` × `s[1]` × `s[2]` grid of cells, its lattice points
/// placed by `place`: the six sides' faces, counter-clockwise seen from outside.
fn grid_box(s: [u32; 3], place: impl Fn([u32; 3]) -> Point3) -> Cage {
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut points = Vec::new();
    let mut faces = Vec::new();
    let mut id = |ijk: [u32; 3], points: &mut Vec<Point3>| -> u32 {
        *index.entry(ijk).or_insert_with(|| {
            points.push(place(ijk));
            (points.len() - 1) as u32
        })
    };
    // Each side: the axis it is square to, which end, and its two in-plane axes in the
    // order that runs counter-clockwise seen from outside.
    for axis in 0..3 {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        for high in [false, true] {
            let fixed = if high { s[axis] } else { 0 };
            for i in 0..s[a] {
                for j in 0..s[b] {
                    let corner = |di: u32, dj: u32| {
                        let mut ijk = [0u32; 3];
                        ijk[axis] = fixed;
                        ijk[a] = i + di;
                        ijk[b] = j + dj;
                        ijk
                    };
                    let quad = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                    let mut f = quad.map(|q| id(q, &mut points));
                    if !high {
                        f.reverse();
                    }
                    faces.push(f);
                }
            }
        }
    }
    Cage { points, faces }
}

fn average(points: impl IntoIterator<Item = Point3>) -> Point3 {
    let (mut x, mut y, mut z, mut n) = (0.0, 0.0, 0.0, 0.0);
    for p in points {
        x += p.x;
        y += p.y;
        z += p.z;
        n += 1.0;
    }
    if n == 0.0 {
        return Point3::new(0.0, 0.0, 0.0);
    }
    Point3::new(x / n, y / n, z / n)
}

fn mid(a: Point3, b: Point3) -> Point3 {
    Point3::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0)
}

/// A point of a Bézier patch: `u` and `v` from 0 to 1.
pub fn patch_point(patch: &Patch, u: f64, v: f64) -> Point3 {
    let basis = |t: f64| {
        let s = 1.0 - t;
        [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
    };
    let (bu, bv) = (basis(u), basis(v));
    let mut out = Point3::new(0.0, 0.0, 0.0);
    for i in 0..4 {
        for j in 0..4 {
            let w = bu[i] * bv[j];
            let q = patch[i][j];
            out = Point3::new(out.x + w * q.x, out.y + w * q.y, out.z + w * q.z);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec3;

    fn distance(a: Point3, b: Point3) -> f64 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
    }

    #[test]
    fn the_primitives_are_closed_cages() {
        for cage in [
            Cage::box_cage([10.0, 20.0, 30.0], [1, 1, 1]),
            Cage::box_cage([10.0, 20.0, 30.0], [2, 3, 4]),
            Cage::quadball(5.0, 3),
            Cage::cylinder(5.0, 12.0, 8, 3),
            Cage::torus(10.0, 3.0, 8, 6),
        ] {
            cage.validate().unwrap();
            let sub = cage.subdivide();
            sub.validate().unwrap();
            assert_eq!(sub.faces.len(), 4 * cage.faces.len());
            // Euler's characteristic is kept by subdividing: V − E + F.
            let euler =
                |c: &Cage| c.points.len() as i64 - c.edges().len() as i64 + c.faces.len() as i64;
            assert_eq!(euler(&sub), euler(&cage));
        }
        assert_eq!(Cage::box_cage([1.0; 3], [1, 1, 1]).points.len(), 8);
        assert_eq!(
            Cage::box_cage([1.0; 3], [2, 3, 4]).faces.len(),
            2 * (6 + 8 + 12)
        );
    }

    #[test]
    fn a_broken_cage_is_refused() {
        let mut open = Cage::box_cage([1.0; 3], [1, 1, 1]);
        open.faces.pop();
        assert!(matches!(open.validate(), Err(CageError::Open(..))));
        let mut flipped = Cage::box_cage([1.0; 3], [1, 1, 1]);
        flipped.faces[0].reverse();
        assert!(matches!(flipped.validate(), Err(CageError::Tangled(..))));
        let mut bad = Cage::box_cage([1.0; 3], [1, 1, 1]);
        bad.faces[0][1] = 99;
        assert_eq!(bad.validate(), Err(CageError::BadFace(0)));
        assert_eq!(Cage::default().validate(), Err(CageError::Empty));
    }

    #[test]
    fn the_patches_meet_exactly_along_shared_edges() {
        for cage in [
            Cage::box_cage([10.0, 20.0, 30.0], [1, 2, 1]),
            Cage::torus(10.0, 3.0, 6, 5),
        ] {
            let sub = cage.subdivide();
            let patches = sub.patches();
            // The boundary curve of each face edge, as four control points, keyed by the
            // directed edge; its twin runs the other way.
            let mut curves: HashMap<(u32, u32), [Point3; 4]> = HashMap::new();
            for (f, p) in sub.faces.iter().zip(&patches) {
                let sides = [
                    ((f[0], f[1]), [p[0][0], p[1][0], p[2][0], p[3][0]]),
                    ((f[1], f[2]), [p[3][0], p[3][1], p[3][2], p[3][3]]),
                    ((f[2], f[3]), [p[3][3], p[2][3], p[1][3], p[0][3]]),
                    ((f[3], f[0]), [p[0][3], p[0][2], p[0][1], p[0][0]]),
                ];
                for (key, curve) in sides {
                    curves.insert(key, curve);
                }
            }
            for (&(a, b), curve) in &curves {
                let mut twin = curves[&(b, a)];
                twin.reverse();
                assert_eq!(*curve, twin, "edge {a}-{b}");
            }
        }
    }

    #[test]
    fn corners_are_the_limit_positions() {
        let cage = Cage::box_cage([10.0, 20.0, 30.0], [1, 1, 1]);
        let sub = cage.subdivide();
        let patches = sub.patches();
        // Catmull–Clark's limit mask: n² of the point, 4 of each neighbour along an edge, 1
        // of each across a face, over n (n + 5).
        let limit = |v: u32| {
            let mut around: Vec<u32> = Vec::new();
            let mut across: Vec<u32> = Vec::new();
            for f in &sub.faces {
                if let Some(k) = f.iter().position(|&q| q == v) {
                    around.push(f[(k + 1) % 4]);
                    across.push(f[(k + 2) % 4]);
                }
            }
            let n = around.len() as f64;
            let p = |i: u32| sub.points[i as usize];
            let mut sum = [n * n * p(v).x, n * n * p(v).y, n * n * p(v).z];
            for &e in &around {
                sum = [
                    sum[0] + 4.0 * p(e).x,
                    sum[1] + 4.0 * p(e).y,
                    sum[2] + 4.0 * p(e).z,
                ];
            }
            for &d in &across {
                sum = [sum[0] + p(d).x, sum[1] + p(d).y, sum[2] + p(d).z];
            }
            let w = n * (n + 5.0);
            Point3::new(sum[0] / w, sum[1] / w, sum[2] / w)
        };
        for (f, p) in sub.faces.iter().zip(&patches) {
            assert!(distance(p[0][0], limit(f[0])) < 1e-12);
        }
        // Subdividing again and again brings a point there: the first points of a
        // subdivided cage are the points before it, moved.
        let mut deep = sub.clone();
        for _ in 0..6 {
            deep = deep.subdivide();
        }
        for (f, p) in sub.faces.iter().zip(&patches) {
            let after = deep.points[f[0] as usize];
            assert!(distance(p[0][0], after) < 0.05, "{:?} {:?}", p[0][0], after);
        }
    }

    #[test]
    fn a_regular_surface_is_the_bicubic_b_spline() {
        // On a torus every point has four faces round it: the patches join with matching
        // first derivatives across every edge (the uniform B-spline surface is C2).
        let cage = Cage::torus(10.0, 3.0, 8, 6);
        let patches = cage.patches();
        let d = |p: &Patch, u: f64, v: f64, du: bool| {
            let h = 1e-5;
            let (a, b) = if du {
                (patch_point(p, u + h, v), patch_point(p, u - h, v))
            } else {
                (patch_point(p, u, v + h), patch_point(p, u, v - h))
            };
            Vec3::new(
                (a.x - b.x) / (2.0 * h),
                (a.y - b.y) / (2.0 * h),
                (a.z - b.z) / (2.0 * h),
            )
        };
        // Face (i, j) and its neighbour (i + 1, j) along u share the edge u = 1 / u = 0.
        let m = 6;
        for i in 0..8u32 {
            for j in 0..m {
                let here = &patches[(i * m + j) as usize];
                let next = &patches[(((i + 1) % 8) * m + j) as usize];
                for v in [0.25, 0.5, 0.75] {
                    let a = patch_point(here, 1.0, v);
                    let b = patch_point(next, 0.0, v);
                    assert!(distance(a, b) < 1e-9);
                    let (da, db) = (d(here, 1.0 - 1e-4, v, true), d(next, 1e-4, v, true));
                    let gap =
                        ((da.x - db.x).powi(2) + (da.y - db.y).powi(2) + (da.z - db.z).powi(2))
                            .sqrt();
                    assert!(gap < 1e-2 * (da.x.hypot(da.y).hypot(da.z)), "{gap}");
                }
            }
        }
    }

    #[test]
    fn a_ball_lies_just_inside_its_sphere() {
        let r = 10.0;
        let patches = Cage::quadball(r, 3).surface().unwrap();
        let origin = Point3::new(0.0, 0.0, 0.0);
        for p in &patches {
            for (u, v) in [(0.0, 0.0), (0.5, 0.5), (0.3, 0.8)] {
                let d = distance(patch_point(p, u, v), origin);
                assert!(d < r + 1e-9 && d > 0.85 * r, "{d}");
            }
        }
    }

    #[test]
    fn moving_points_moves_the_surface() {
        let mut cage = Cage::box_cage([10.0, 10.0, 10.0], [1, 1, 1]);
        let top: Vec<u32> = (0..cage.points.len() as u32)
            .filter(|&i| cage.points[i as usize].z > 0.0)
            .collect();
        let before = cage.surface().unwrap();
        cage.move_points(&top, Vec3::new(0.0, 0.0, 5.0));
        let after = cage.surface().unwrap();
        let highest = |s: &[Patch]| {
            s.iter()
                .flat_map(|p| p.iter().flatten().map(|q| q.z))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        assert!(highest(&after) > highest(&before) + 2.0);
    }
}
