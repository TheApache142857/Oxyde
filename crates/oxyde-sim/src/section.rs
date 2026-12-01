//! Sections and probes of a result plot.
//!
//! A section takes away the part of a plot on one side of a plane: the boundary's
//! triangles are clipped there, and the elements the plane goes through are cut, so that
//! the inside shows in the plot's colours, as SolidWorks' section plots show it. A probe
//! reads a plot at a point picked on it, on the boundary or on a section's cut.
//!
//! Both work on the plot's triangles, whose corners are nodes or points on the line
//! between two nodes. A value or a position at a corner is the same mix of the nodes'
//! values or positions, so one cut serves every quantity, every time of a transient study
//! and every deformation scale. Ten-node elements are cut as their eight four-node
//! children (their corners and edge nodes), and the boundary as the four triangles of each
//! facet, as [`crate::plot::bands`] draws it: the values vary linearly over every
//! triangle drawn.

// Indices into the mesh (validated by the solve that made the values) and into arrays
// sized here.
#![allow(clippy::indexing_slicing)]

use std::collections::{HashMap, HashSet};

use oxyde_generative::math::{V3, cross, dot, lerp, norm, normalize, sub};

use crate::mesh::{EDGES, TetMesh};
use crate::plot::{Band, boundary_triangles};

/// The face label of the triangles a section's cut through the elements makes.
pub const SECTION_LABEL: u32 = u32::MAX - 1;

/// How far outside a triangle (in barycentric terms) a ray may pass and still hit it, so
/// that a ray through a shared edge hits one of the two triangles.
const RAY_EDGE_TOLERANCE: f64 = 1e-9;

/// A plane cutting a plot open: what lies on the side its normal points to is taken away.
/// It is placed on the mesh as meshed (the nodes' own positions), so it cuts the same
/// elements whatever the deformation drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub origin: V3,
    /// Of unit length.
    pub normal: V3,
}

impl Section {
    /// The plane through `origin` that takes away the side `normal` points to; `None` for a
    /// normal of no length.
    pub fn new(origin: V3, normal: V3) -> Option<Section> {
        Some(Section {
            origin,
            normal: normalize(normal)?,
        })
    }

    /// How far `p` lies on the side taken away; negative on the side kept.
    fn distance(&self, p: V3) -> f64 {
        dot(sub(p, self.origin), self.normal)
    }
}

/// A corner of a plot triangle: a node, or the point at `t` along the line from the first
/// node to the second (the smaller index first).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Corner {
    Node(u32),
    Between(u32, u32, f64),
}

impl Corner {
    /// The nodes it is mixed from, and their weights.
    fn weights(self) -> [(u32, f64); 2] {
        match self {
            Corner::Node(n) => [(n, 1.0), (n, 0.0)],
            Corner::Between(a, b, t) => [(a, 1.0 - t), (b, t)],
        }
    }

    /// Where it is, `positions` giving every node's.
    fn position(self, positions: &[V3]) -> V3 {
        let at = |n: u32| positions.get(n as usize).copied().unwrap_or([0.0; 3]);
        match self {
            Corner::Node(n) => at(n),
            Corner::Between(a, b, t) => lerp(at(a), at(b), t),
        }
    }

    /// Its value, `value` giving every node's.
    fn value(self, value: &impl Fn(u32) -> f64) -> f64 {
        match self {
            Corner::Node(n) => value(n),
            Corner::Between(a, b, t) => value(a) + (value(b) - value(a)) * t,
        }
    }
}

/// The point between nodes `a` and `b` where the distance to a section, `da` at `a` and
/// `db` at `b`, goes through zero.
fn between(a: u32, b: u32, da: f64, db: f64) -> Corner {
    let t = if da != db {
        (da / (da - db)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    if a <= b {
        Corner::Between(a, b, t)
    } else {
        Corner::Between(b, a, 1.0 - t)
    }
}

/// The triangles a plot draws, each with its face label, counter-clockwise seen from
/// outside: the boundary's and, with a `section`, the part of them it keeps and its cut
/// through the elements, labelled [`SECTION_LABEL`].
pub fn plot_triangles(mesh: &TetMesh, section: Option<&Section>) -> Vec<([Corner; 3], u32)> {
    let boundary = boundary_triangles(mesh);
    let Some(section) = section else {
        return boundary
            .into_iter()
            .map(|(t, label)| (t.map(Corner::Node), label))
            .collect();
    };
    let distances: Vec<f64> = mesh.nodes.iter().map(|&p| section.distance(p)).collect();
    let d = |n: u32| distances.get(n as usize).copied().unwrap_or(0.0);
    let mut out = Vec::new();
    for (triangle, label) in boundary {
        fan(&clip_to_kept(triangle, &d), label, &mut out);
    }
    for e in 0..mesh.tets.len() {
        // Straight-sided elements: an element whose corners are all on one side lies
        // wholly on it, its edge nodes included.
        let corners = mesh.tets[e];
        if corners.iter().all(|&n| d(n) <= 0.0) || corners.iter().all(|&n| d(n) > 0.0) {
            continue;
        }
        let (children, count) = children(mesh, e);
        for child in &children[..count] {
            let points = cut_tet(*child, &d);
            if points.len() >= 3 {
                fan(
                    &around(points, &mesh.nodes, section),
                    SECTION_LABEL,
                    &mut out,
                );
            }
        }
    }
    out
}

/// The part of a boundary triangle on the side a section keeps.
fn clip_to_kept(triangle: [u32; 3], d: &impl Fn(u32) -> f64) -> Vec<Corner> {
    let kept = |n: u32| d(n) <= 0.0;
    if triangle.iter().all(|&n| kept(n)) {
        return triangle.map(Corner::Node).to_vec();
    }
    let mut out = Vec::with_capacity(4);
    for k in 0..3 {
        let (p, q) = (triangle[k], triangle[(k + 1) % 3]);
        if kept(p) {
            out.push(Corner::Node(p));
        }
        if kept(p) != kept(q) {
            out.push(between(p, q, d(p), d(q)));
        }
    }
    out
}

/// The four-node elements an element is drawn as: itself, or the eight children of a
/// ten-node element (one at each corner, four around the diagonal between the middles of
/// edges 0–2 and 1–3), with how many there are.
fn children(mesh: &TetMesh, e: usize) -> ([[u32; 4]; 8], usize) {
    let t = mesh.tets[e];
    match mesh.edge_nodes.as_ref().and_then(|m| m.get(e)) {
        None => ([t; 8], 1),
        // In `EDGES` order: 0–1, 1–2, 0–2, 0–3, 1–3, 2–3.
        Some(&[e01, e12, e02, e03, e13, e23]) => (
            [
                [t[0], e01, e02, e03],
                [e01, t[1], e12, e13],
                [e02, e12, t[2], e23],
                [e03, e13, e23, t[3]],
                [e02, e13, e01, e12],
                [e02, e13, e12, e23],
                [e02, e13, e23, e03],
                [e02, e13, e03, e01],
            ],
            8,
        ),
    }
}

/// Where a section crosses the edges of a four-node element: three or four points, or
/// none when it does not go through it.
fn cut_tet(nodes: [u32; 4], d: &impl Fn(u32) -> f64) -> Vec<Corner> {
    let mut out = Vec::with_capacity(4);
    for (i, j) in EDGES {
        let (a, b) = (nodes[i], nodes[j]);
        if (d(a) <= 0.0) != (d(b) <= 0.0) {
            out.push(between(a, b, d(a), d(b)));
        }
    }
    out
}

/// The points of a section's cut through one element, in turn around their middle,
/// counter-clockwise seen from the side taken away.
fn around(points: Vec<Corner>, nodes: &[V3], section: &Section) -> Vec<Corner> {
    let n = section.normal;
    let axis = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize(cross(n, axis)).unwrap_or([0.0, 0.0, 1.0]);
    let v = cross(n, u);
    let at: Vec<V3> = points.iter().map(|c| c.position(nodes)).collect();
    let count = at.len() as f64;
    let middle = at.iter().fold([0.0; 3], |m, p| {
        [
            m[0] + p[0] / count,
            m[1] + p[1] / count,
            m[2] + p[2] / count,
        ]
    });
    let mut order: Vec<(f64, Corner)> = points
        .into_iter()
        .zip(&at)
        .map(|(c, &p)| {
            let r = sub(p, middle);
            (dot(r, v).atan2(dot(r, u)), c)
        })
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    order.into_iter().map(|(_, c)| c).collect()
}

/// A convex polygon's triangles, from its first corner.
fn fan(polygon: &[Corner], label: u32, out: &mut Vec<([Corner; 3], u32)>) {
    for k in 1..polygon.len().saturating_sub(1) {
        out.push(([polygon[0], polygon[k], polygon[k + 1]], label));
    }
}

/// The plot [`crate::plot::bands`] makes, cut open by `section`: the boundary it keeps and
/// its cut through the elements (labelled [`SECTION_LABEL`]), at `positions` (one per node:
/// the nodes displaced, or not), in `count` bands of equal width between `range.0` and
/// `range.1` of `values` (one per node; values outside the range go to the end bands).
pub fn section_bands(
    mesh: &TetMesh,
    positions: &[V3],
    values: &[f64],
    range: (f64, f64),
    count: usize,
    section: &Section,
) -> Vec<Band> {
    let count = count.max(1);
    let (lo, hi) = range;
    let width = (hi - lo) / count as f64;
    let flat = !(width.is_finite() && width > 0.0);
    let value = |n: u32| -> f64 {
        let v = values.get(n as usize).copied().unwrap_or(lo);
        if v.is_nan() {
            lo
        } else {
            v.clamp(lo.min(hi), hi.max(lo))
        }
    };
    let band_of = |v: f64| -> u32 {
        if flat {
            return 0;
        }
        (((v - lo) / width).floor().max(0.0) as usize).min(count - 1) as u32
    };
    let level_value = |level: u32| lo + width * f64::from(level);
    let mut groups: Vec<Band> = Vec::new();
    let mut group_of: HashMap<(u32, u32), usize> = HashMap::new();
    let mut vertex_of: Vec<HashMap<[u64; 3], u32>> = Vec::new();
    for (triangle, label) in plot_triangles(mesh, Some(section)) {
        let corners: Vec<(V3, f64)> = triangle
            .iter()
            .map(|c| (c.position(positions), c.value(&value)))
            .collect();
        let bands: Vec<u32> = corners.iter().map(|c| band_of(c.1)).collect();
        let first = bands.iter().copied().min().unwrap_or(0);
        let last = bands.iter().copied().max().unwrap_or(0);
        for band in first..=last {
            let mut polygon = corners.clone();
            if band > first {
                polygon = clip_at(&polygon, level_value(band), true);
            }
            if band < last {
                polygon = clip_at(&polygon, level_value(band + 1), false);
            }
            if polygon.len() < 3 {
                continue;
            }
            let g = *group_of.entry((label, band)).or_insert_with(|| {
                groups.push(Band {
                    label,
                    band,
                    ..Band::default()
                });
                vertex_of.push(HashMap::new());
                groups.len() - 1
            });
            let ids: Vec<u32> = polygon
                .iter()
                .map(|&(p, _)| {
                    let group = &mut groups[g];
                    *vertex_of[g].entry(p.map(f64::to_bits)).or_insert_with(|| {
                        group.positions.push(p.map(|c| c as f32));
                        (group.positions.len() - 1) as u32
                    })
                })
                .collect();
            for k in 1..polygon.len() - 1 {
                // A band touching a corner exactly leaves slivers of no area: not drawn.
                let (a, b, c) = (polygon[0].0, polygon[k].0, polygon[k + 1].0);
                let (e1, e2) = (sub(b, a), sub(c, a));
                if norm(cross(e1, e2)) <= 1e-9 * norm(e1) * norm(e2) {
                    continue;
                }
                groups[g].triangles.push([ids[0], ids[k], ids[k + 1]]);
            }
        }
    }
    groups.retain(|g| !g.triangles.is_empty());
    groups
}

/// The part of a polygon whose values are at least (`above`) or at most `level`, with the
/// points where its sides cross it.
fn clip_at(polygon: &[(V3, f64)], level: f64, above: bool) -> Vec<(V3, f64)> {
    let inside = |v: f64| if above { v >= level } else { v <= level };
    let mut out = Vec::with_capacity(polygon.len() + 2);
    for (k, &p) in polygon.iter().enumerate() {
        let q = polygon[(k + 1) % polygon.len()];
        if inside(p.1) {
            out.push(p);
        }
        if inside(p.1) != inside(q.1) {
            // From the same end whichever triangle the side belongs to, so that the two
            // triangles on either side of it make the same point, to the bit.
            let (a, b) = if p.0.map(f64::to_bits) <= q.0.map(f64::to_bits) {
                (p, q)
            } else {
                (q, p)
            };
            let t = if b.1 != a.1 {
                ((level - a.1) / (b.1 - a.1)).clamp(0.0, 1.0)
            } else {
                0.5
            };
            out.push((lerp(a.0, b.0, t), level));
        }
    }
    out
}

/// The mesh's edges as [`crate::plot::mesh_edges`] draws them, cut open by `section`: the
/// boundary's element edges as far as the section keeps them, and the outline of each
/// element the section goes through, at `positions` (one per node).
pub fn section_edges(mesh: &TetMesh, positions: &[V3], section: &Section) -> Vec<Vec<[f32; 3]>> {
    let distances: Vec<f64> = mesh.nodes.iter().map(|&p| section.distance(p)).collect();
    let d = |n: u32| distances.get(n as usize).copied().unwrap_or(0.0);
    let at = |c: Corner| c.position(positions).map(|v| v as f32);
    let mut out = Vec::new();
    let mut seen: HashSet<(u32, u32)> = HashSet::new();
    for f in &mesh.facets {
        let corners = mesh.facet_corners(f);
        let middles = mesh.facet_edge_nodes(f);
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            if !seen.insert((a.min(b), a.max(b))) {
                continue;
            }
            let nodes = match middles {
                Some(m) => vec![a, m[k], b],
                None => vec![a, b],
            };
            // The runs of the edge on the side kept.
            let mut run: Vec<[f32; 3]> = Vec::new();
            for pair in nodes.windows(2) {
                let (p, q) = (pair[0], pair[1]);
                let (keep_p, keep_q) = (d(p) <= 0.0, d(q) <= 0.0);
                if keep_p && run.is_empty() {
                    run.push(at(Corner::Node(p)));
                }
                match (keep_p, keep_q) {
                    (true, true) => run.push(at(Corner::Node(q))),
                    (true, false) => {
                        run.push(at(between(p, q, d(p), d(q))));
                        out.push(std::mem::take(&mut run));
                    }
                    (false, true) => {
                        run.push(at(between(p, q, d(p), d(q))));
                        run.push(at(Corner::Node(q)));
                    }
                    (false, false) => {}
                }
            }
            if run.len() >= 2 {
                out.push(run);
            }
        }
    }
    // The cut's outline, element by element: straight-sided elements are cut along their
    // corners' edges, and each line between two elements once.
    // Each end of a line is a node, or the point between two nodes.
    type End = (u32, u32);
    let mut drawn: HashSet<(End, End)> = HashSet::new();
    let end = |c: Corner| match c {
        Corner::Node(n) => (n, n),
        Corner::Between(a, b, _) => (a, b),
    };
    for corners in &mesh.tets {
        if corners.iter().all(|&n| d(n) <= 0.0) || corners.iter().all(|&n| d(n) > 0.0) {
            continue;
        }
        let outline = around(cut_tet(*corners, &d), &mesh.nodes, section);
        for k in 0..outline.len() {
            let (p, q) = (outline[k], outline[(k + 1) % outline.len()]);
            let (ep, eq) = (end(p), end(q));
            if ep == eq || !drawn.insert((ep.min(eq), ep.max(eq))) {
                continue;
            }
            out.push(vec![at(p), at(q)]);
        }
    }
    out
}

/// A point picked on a plot: the mix of nodes it is, and the face label of the triangle
/// it lies on ([`SECTION_LABEL`] on a section's cut).
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    /// The nodes and their weights, which add up to 1, each node once.
    pub weights: Vec<(u32, f64)>,
    pub label: u32,
}

impl Probe {
    /// The value there, `values` holding one per node.
    pub fn value(&self, values: &[f64]) -> f64 {
        self.weights
            .iter()
            .map(|&(n, w)| w * values.get(n as usize).copied().unwrap_or(f64::NAN))
            .sum()
    }

    /// Where it is, `positions` holding every node's (displaced or not).
    pub fn position(&self, positions: &[V3]) -> V3 {
        self.weights.iter().fold([0.0; 3], |p, &(n, w)| {
            let q = positions.get(n as usize).copied().unwrap_or([0.0; 3]);
            [p[0] + w * q[0], p[1] + w * q[1], p[2] + w * q[2]]
        })
    }
}

/// The point of the plot that the ray from `origin` along `direction` meets first, the
/// plot drawn at `positions` (one per node) and cut open by `section`; `None` when the ray
/// misses it.
pub fn probe(
    mesh: &TetMesh,
    positions: &[V3],
    origin: V3,
    direction: V3,
    section: Option<&Section>,
) -> Option<Probe> {
    let mut best: Option<(f64, [Corner; 3], f64, f64, u32)> = None;
    for (triangle, label) in plot_triangles(mesh, section) {
        let [a, b, c] = triangle.map(|k| k.position(positions));
        let Some((t, u, v)) = ray_triangle(origin, direction, a, b, c) else {
            continue;
        };
        if best.as_ref().is_none_or(|hit| t < hit.0) {
            best = Some((t, triangle, u, v, label));
        }
    }
    let (_, triangle, u, v, label) = best?;
    let mut weights: Vec<(u32, f64)> = Vec::new();
    for (corner, w) in triangle.into_iter().zip([1.0 - u - v, u, v]) {
        for (n, share) in corner.weights() {
            let w = w * share;
            if w <= 0.0 {
                continue;
            }
            match weights.iter_mut().find(|e| e.0 == n) {
                Some(e) => e.1 += w,
                None => weights.push((n, w)),
            }
        }
    }
    let total: f64 = weights.iter().map(|e| e.1).sum();
    if total.is_nan() || total <= 0.0 {
        return None;
    }
    for e in &mut weights {
        e.1 /= total;
    }
    weights.sort_by_key(|e| e.0);
    Some(Probe { weights, label })
}

/// Where the ray from `o` along `d` meets the triangle `a`, `b`, `c` (Möller and
/// Trumbore): how far along the ray, in lengths of `d`, and the barycentric coordinates of
/// `b` and `c` there.
fn ray_triangle(o: V3, d: V3, a: V3, b: V3, c: V3) -> Option<(f64, f64, f64)> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() <= 1e-12 * norm(e1) * norm(e2) * norm(d) {
        return None;
    }
    let s = sub(o, a);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    let tolerance = RAY_EDGE_TOLERANCE;
    if u < -tolerance || v < -tolerance || u + v > 1.0 + tolerance {
        return None;
    }
    let t = dot(e2, q) / det;
    if t.is_nan() || t <= 0.0 {
        return None;
    }
    let (u, v) = (u.max(0.0), v.max(0.0));
    let sum = u + v;
    let (u, v) = if sum > 1.0 {
        (u / sum, v / sum)
    } else {
        (u, v)
    };
    Some((t, u, v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(b: &Band) -> f64 {
        b.triangles
            .iter()
            .map(|t| {
                let p = t.map(|i| b.positions[i as usize].map(f64::from));
                0.5 * norm(cross(sub(p[1], p[0]), sub(p[2], p[0])))
            })
            .sum()
    }

    /// A 10 × 1 × 1 box along X, four- and ten-node, and the value x at each node.
    fn boxes() -> Vec<(TetMesh, Vec<f64>)> {
        let linear = TetMesh::structured_box([0.0; 3], [10.0, 1.0, 1.0], [5, 1, 1]);
        let mut quadratic = linear.clone();
        quadratic.make_quadratic();
        [linear, quadratic]
            .into_iter()
            .map(|m| {
                let x = m.nodes.iter().map(|p| p[0]).collect();
                (m, x)
            })
            .collect()
    }

    #[test]
    fn a_section_keeps_one_side_and_closes_it_with_its_cut() {
        // On a plane of nodes (x = 4) and through the middle of elements (x = 5).
        for (mesh, x) in boxes() {
            for at in [4.0, 5.0] {
                let section = Section::new([at, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
                let bands = section_bands(&mesh, &mesh.nodes, &x, (0.0, 10.0), 10, &section);
                let cut: f64 = bands
                    .iter()
                    .filter(|b| b.label == SECTION_LABEL)
                    .map(area)
                    .sum();
                let kept: f64 = bands
                    .iter()
                    .filter(|b| b.label != SECTION_LABEL)
                    .map(area)
                    .sum();
                assert!((cut - 1.0).abs() < 1e-5, "cut at {at}: {cut}");
                // Four sides of at × 1 and the end at x = 0.
                assert!(
                    (kept - (4.0 * at + 1.0)).abs() < 1e-5,
                    "kept at {at}: {kept}"
                );
                for b in &bands {
                    for p in &b.positions {
                        let px = f64::from(p[0]);
                        assert!(px <= at + 1e-5, "{px} beyond the section at {at}");
                        // The value is x: each point lies in its band.
                        assert!(
                            px >= f64::from(b.band) - 1e-5 && px <= f64::from(b.band) + 1.0 + 1e-5,
                            "band {} at x {px}",
                            b.band
                        );
                    }
                    if b.label == SECTION_LABEL {
                        assert_eq!(b.band, at as u32);
                    }
                }
            }
        }
    }

    #[test]
    fn the_cut_faces_the_side_taken_away() {
        for (mesh, x) in boxes() {
            let section = Section::new([5.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
            let bands = section_bands(&mesh, &mesh.nodes, &x, (0.0, 10.0), 1, &section);
            for b in bands.iter().filter(|b| b.label == SECTION_LABEL) {
                for t in &b.triangles {
                    let p = t.map(|i| b.positions[i as usize].map(f64::from));
                    let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                    assert!(n[0] > 0.0, "{n:?}");
                }
            }
        }
    }

    #[test]
    fn the_mesh_cut_open_stops_at_the_section_and_outlines_its_cut() {
        for (mesh, _) in boxes() {
            let section = Section::new([5.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
            let edges = section_edges(&mesh, &mesh.nodes, &section);
            assert!(edges.iter().all(|e| e.len() >= 2));
            assert!(
                edges
                    .iter()
                    .flatten()
                    .all(|p| f64::from(p[0]) <= 5.0 + 1e-5)
            );
            // The cut's outline: lines in the plane, around the 1 × 1 square at least.
            let outline: Vec<&Vec<[f32; 3]>> = edges
                .iter()
                .filter(|e| e.iter().all(|p| (f64::from(p[0]) - 5.0).abs() < 1e-5))
                .collect();
            let length: f64 = outline
                .iter()
                .map(|e| {
                    let (a, b) = (e[0].map(f64::from), e[e.len() - 1].map(f64::from));
                    norm(sub(b, a))
                })
                .sum();
            assert!(length >= 4.0 - 1e-5, "{length}");
            // Every edge of the box's ends and sides before x = 5 is there, whole.
            let whole = edges
                .iter()
                .filter(|e| e.iter().all(|p| f64::from(p[0]) < 5.0 - 1e-5))
                .count();
            assert!(whole > 0);
        }
    }

    #[test]
    fn a_probe_reads_the_value_where_the_ray_meets_the_plot() {
        for (mesh, x) in boxes() {
            // Down onto the top face, at x = 3.
            let p = probe(&mesh, &mesh.nodes, [3.0, 0.5, 5.0], [0.0, 0.0, -1.0], None).unwrap();
            assert!((p.value(&x) - 3.0).abs() < 1e-9, "{}", p.value(&x));
            let at = p.position(&mesh.nodes);
            assert!(
                (at[0] - 3.0).abs() < 1e-9 && (at[2] - 1.0).abs() < 1e-9,
                "{at:?}"
            );
            assert!((p.weights.iter().map(|w| w.1).sum::<f64>() - 1.0).abs() < 1e-12);
            // Along −X from beyond the end: the end at x = 10, or the cut at x = 5.
            let end = probe(&mesh, &mesh.nodes, [20.0, 0.4, 0.3], [-1.0, 0.0, 0.0], None).unwrap();
            assert!((end.value(&x) - 10.0).abs() < 1e-9);
            let section = Section::new([5.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
            let cut = probe(
                &mesh,
                &mesh.nodes,
                [20.0, 0.4, 0.3],
                [-1.0, 0.0, 0.0],
                Some(&section),
            )
            .unwrap();
            assert!((cut.value(&x) - 5.0).abs() < 1e-9, "{}", cut.value(&x));
            assert_eq!(cut.label, SECTION_LABEL);
            // What the section took away is not there to probe.
            assert!(
                probe(
                    &mesh,
                    &mesh.nodes,
                    [7.0, 0.5, 5.0],
                    [0.0, 0.0, -1.0],
                    Some(&section)
                )
                .is_none()
            );
            // Away from the box.
            assert!(probe(&mesh, &mesh.nodes, [3.0, 5.0, 5.0], [0.0, 0.0, -1.0], None).is_none());
        }
    }

    #[test]
    fn a_probe_follows_the_deformed_plot() {
        let (mesh, x) = boxes().remove(0);
        // Everything 2 mm up: the ray meets the top face at z = 3, x = 3 still.
        let moved: Vec<V3> = mesh
            .nodes
            .iter()
            .map(|p| [p[0], p[1], p[2] + 2.0])
            .collect();
        let p = probe(&mesh, &moved, [3.0, 0.5, 5.0], [0.0, 0.0, -1.0], None).unwrap();
        assert!((p.value(&x) - 3.0).abs() < 1e-9);
        assert!((p.position(&moved)[2] - 3.0).abs() < 1e-9);
        assert!((p.position(&mesh.nodes)[2] - 1.0).abs() < 1e-9);
    }
}
