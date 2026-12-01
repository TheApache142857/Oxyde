//! Section View cut from the display mesh: what follows the slider on a model of any
//! size. A solid's display mesh is clipped at the section plane, triangle by triangle, and
//! the cut's face is made from the mesh too: the triangles the plane goes through give the
//! segments of the cut, which close into loops (the mesh is watertight where its faces
//! share their edges' points), and the loops, nested by what lies inside what, are filled
//! by ear clipping, each hole joined to the loop around it first. The cut is true to the
//! picture, within the display's precision; the kernel's cut (`section_view.rs`) gives the
//! true faces and area, and takes a boolean per solid.

// Indices into the mesh's own arrays and into arrays sized here.
#![allow(clippy::indexing_slicing)]

use std::collections::HashMap;

use oxyde_kernel::FaceMesh;

type P3 = [f64; 3];
type P2 = [f64; 2];
/// A loop of the cut: each point in the plane's coordinates and in the solid's.
type Loop = Vec<(P2, P3)>;

/// How small the turn at a point of a loop may be, against the loop's size squared, for
/// the point to lie on the line through its neighbours.
const COLLINEAR: f64 = 1e-12;

/// A solid's display mesh cut by a plane.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MeshCut {
    /// The part of each face given that the cut keeps, in the same order; empty for a
    /// face wholly on the side taken away.
    pub(crate) faces: Vec<FaceMesh>,
    /// The kept runs of the edges given, then the outline of the cut.
    pub(crate) edges: Vec<Vec<[f32; 3]>>,
    /// The face the cut makes, counter-clockwise seen from the side taken away; empty when
    /// the plane misses the solid.
    pub(crate) cap: FaceMesh,
    /// Its area, in the mesh's units squared.
    pub(crate) cap_area: f64,
    /// Chains of the cut that did not close (a mesh with gaps): nothing is filled inside
    /// them.
    pub(crate) open: usize,
}

/// `faces` and `edges` of one solid's display mesh, in the solid's coordinates, against
/// the plane through `origin` whose unit `normal` points to the side taken away.
pub(crate) fn cut_mesh(
    faces: &[FaceMesh],
    edges: &[Vec<[f32; 3]>],
    origin: P3,
    normal: P3,
) -> MeshCut {
    let distance = |p: P3| dot(sub(p, origin), normal);
    let mut out = MeshCut::default();
    let mut segments: Vec<(P3, P3)> = Vec::new();
    for face in faces {
        out.faces.push(clip_face(face, &distance, &mut segments));
    }
    for line in edges {
        clip_line(line, &distance, &mut out.edges);
    }
    let (loops, open) = chain(&segments);
    out.open = open.len();
    let (u, v) = basis(normal);
    let to_plane = |p: P3| {
        let r = sub(p, origin);
        [dot(r, u), dot(r, v)]
    };
    let polygons: Vec<Vec<(P2, P3)>> = loops
        .iter()
        .map(|l| l.iter().map(|&p| (to_plane(p), p)).collect())
        .collect();
    for (outer, holes) in nest(polygons) {
        let polygon = bridge(outer, holes);
        let points: Vec<P2> = polygon.iter().map(|p| p.0).collect();
        for [a, b, c] in ear_clip(&points) {
            let (pa, pb, pc) = (polygon[a].1, polygon[b].1, polygon[c].1);
            let n = cross(sub(pb, pa), sub(pc, pa));
            out.cap_area += 0.5 * norm(n);
            let base = out.cap.positions.len() as u32;
            out.cap.positions.extend([pa, pb, pc].map(to_f32));
            // Counter-clockwise seen from the side taken away.
            out.cap.triangles.push(if dot(n, normal) >= 0.0 {
                [base, base + 1, base + 2]
            } else {
                [base, base + 2, base + 1]
            });
        }
    }
    // The cut's outline: its loops closed, its open chains as they are.
    for (l, closed) in loops
        .iter()
        .map(|l| (l, true))
        .chain(open.iter().map(|l| (l, false)))
    {
        let mut line: Vec<[f32; 3]> = l.iter().map(|&p| to_f32(p)).collect();
        if let Some(&first) = line.first().filter(|_| closed) {
            line.push(first);
        }
        if line.len() >= 2 {
            out.edges.push(line);
        }
    }
    out
}

/// A point between `p` and `q` where the distance to the plane goes through zero,
/// computed from the two in an order fixed by their coordinates, so that the faces on
/// either side of a shared edge make the same point, to the bit.
fn crossing(p: P3, q: P3, distance: &impl Fn(P3) -> f64) -> P3 {
    let (a, b) = if p.map(f64::to_bits) <= q.map(f64::to_bits) {
        (p, q)
    } else {
        (q, p)
    };
    let (da, db) = (distance(a), distance(b));
    let t = if da != db {
        (da / (da - db)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The part of a face on the kept side (distance at most 0), and the segment of the cut
/// through each triangle the plane goes through.
fn clip_face(
    face: &FaceMesh,
    distance: &impl Fn(P3) -> f64,
    segments: &mut Vec<(P3, P3)>,
) -> FaceMesh {
    let at = |i: u32| {
        face.positions
            .get(i as usize)
            .map_or([0.0; 3], |p| p.map(f64::from))
    };
    let d: Vec<f64> = face
        .positions
        .iter()
        .map(|p| distance(p.map(f64::from)))
        .collect();
    let kept = |i: u32| d.get(i as usize).is_none_or(|&x| x <= 0.0);
    if (0..face.positions.len() as u32).all(kept) {
        return face.clone();
    }
    if !(0..face.positions.len() as u32).any(kept) {
        return FaceMesh::default();
    }
    // A point of the kept part: a vertex of the face, or where an edge of it crosses.
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    enum Key {
        Vertex(u32),
        Edge(u32, u32),
    }
    let mut out = FaceMesh::default();
    let mut index: HashMap<Key, u32> = HashMap::new();
    let mut id = |key: Key, out: &mut FaceMesh| -> u32 {
        *index.entry(key).or_insert_with(|| {
            let p = match key {
                Key::Vertex(i) => at(i),
                Key::Edge(a, b) => crossing(at(a), at(b), distance),
            };
            out.positions.push(to_f32(p));
            (out.positions.len() - 1) as u32
        })
    };
    for t in &face.triangles {
        let inside = t.map(kept);
        if inside.iter().all(|&k| k) {
            let ids = t.map(|i| id(Key::Vertex(i), &mut out));
            out.triangles.push(ids);
            continue;
        }
        if !inside.iter().any(|&k| k) {
            continue;
        }
        let mut polygon: Vec<Key> = Vec::with_capacity(4);
        let mut cut: Vec<P3> = Vec::with_capacity(2);
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            if inside[k] {
                polygon.push(Key::Vertex(p));
            }
            if inside[k] != inside[(k + 1) % 3] {
                polygon.push(Key::Edge(p.min(q), p.max(q)));
                cut.push(crossing(at(p), at(q), distance));
            }
        }
        if let [a, b] = cut[..]
            && a != b
        {
            segments.push((a, b));
        }
        let ids: Vec<u32> = polygon.iter().map(|&k| id(k, &mut out)).collect();
        for k in 1..ids.len().saturating_sub(1) {
            out.triangles.push([ids[0], ids[k], ids[k + 1]]);
        }
    }
    out
}

/// The runs of a polyline on the kept side, ended where it crosses the plane.
fn clip_line(line: &[[f32; 3]], distance: &impl Fn(P3) -> f64, out: &mut Vec<Vec<[f32; 3]>>) {
    let mut run: Vec<[f32; 3]> = Vec::new();
    for pair in line.windows(2) {
        let (p, q) = (pair[0].map(f64::from), pair[1].map(f64::from));
        let (keep_p, keep_q) = (distance(p) <= 0.0, distance(q) <= 0.0);
        if keep_p && run.is_empty() {
            run.push(pair[0]);
        }
        match (keep_p, keep_q) {
            (true, true) => run.push(pair[1]),
            (true, false) => {
                run.push(to_f32(crossing(p, q, distance)));
                out.push(std::mem::take(&mut run));
            }
            (false, true) => {
                run.push(to_f32(crossing(p, q, distance)));
                run.push(pair[1]);
            }
            (false, false) => {}
        }
    }
    if run.len() >= 2 {
        out.push(run);
    }
}

/// The segments joined end to end: the loops they close, and the chains that do not.
fn chain(segments: &[(P3, P3)]) -> (Vec<Vec<P3>>, Vec<Vec<P3>>) {
    let key = |p: P3| p.map(f64::to_bits);
    let mut at: HashMap<[u64; 3], Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segments.iter().enumerate() {
        at.entry(key(*a)).or_default().push(i);
        at.entry(key(*b)).or_default().push(i);
    }
    let mut used = vec![false; segments.len()];
    // The next unused segment at `p`, and its other end.
    let next = |p: P3, used: &mut Vec<bool>| -> Option<P3> {
        let list = at.get(&key(p))?;
        let &i = list.iter().find(|&&i| !used[i])?;
        used[i] = true;
        let (a, b) = segments[i];
        Some(if key(a) == key(p) { b } else { a })
    };
    let (mut loops, mut open) = (Vec::new(), Vec::new());
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (first, mut last) = segments[start];
        let mut points = vec![first, last];
        let mut closed = false;
        while let Some(p) = next(last, &mut used) {
            if key(p) == key(first) {
                closed = true;
                break;
            }
            points.push(p);
            last = p;
        }
        if closed && points.len() >= 3 {
            loops.push(points);
        } else {
            // The other way from the start, for the whole chain.
            let mut back = Vec::new();
            let mut p = first;
            while let Some(q) = next(p, &mut used) {
                back.push(q);
                p = q;
            }
            back.reverse();
            back.extend(points);
            open.push(back);
        }
    }
    (loops, open)
}

/// Two unit vectors square to each other and to `n`, with `u × v = n`.
fn basis(n: P3) -> (P3, P3) {
    let helper = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = cross(n, helper);
    let length = norm(u);
    let u = if length > 0.0 {
        [u[0] / length, u[1] / length, u[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    };
    (u, cross(n, u))
}

/// Twice the signed area of a polygon, positive when it turns counter-clockwise.
fn area2(p: &[(P2, P3)]) -> f64 {
    (0..p.len())
        .map(|k| {
            let (a, b) = (p[k].0, p[(k + 1) % p.len()].0);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// Whether `q` lies inside the polygon (crossing number).
fn contains(polygon: &[(P2, P3)], q: P2) -> bool {
    let mut inside = false;
    for k in 0..polygon.len() {
        let (a, b) = (polygon[k].0, polygon[(k + 1) % polygon.len()].0);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if q[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The loops as regions to fill: each outer loop (inside an even number of others),
/// counter-clockwise, with the loops directly inside it as its holes, clockwise.
fn nest(polygons: Vec<Loop>) -> Vec<(Loop, Vec<Loop>)> {
    let polygons: Vec<Loop> = polygons
        .into_iter()
        .map(simplify)
        .filter(|p| p.len() >= 3 && area2(p).abs() > 0.0)
        .collect();
    let areas: Vec<f64> = polygons.iter().map(|p| area2(p).abs()).collect();
    // The loops each one lies inside.
    let inside: Vec<Vec<usize>> = (0..polygons.len())
        .map(|i| {
            (0..polygons.len())
                .filter(|&j| {
                    j != i && areas[j] > areas[i] && contains(&polygons[j], polygons[i][0].0)
                })
                .collect()
        })
        .collect();
    let mut regions: Vec<(Loop, Vec<Loop>)> = Vec::new();
    let mut region_of: HashMap<usize, usize> = HashMap::new();
    let mut order: Vec<usize> = (0..polygons.len()).collect();
    order.sort_by_key(|&i| inside[i].len());
    for i in order {
        let mut p = polygons[i].clone();
        if inside[i].len().is_multiple_of(2) {
            if area2(&p) < 0.0 {
                p.reverse();
            }
            region_of.insert(i, regions.len());
            regions.push((p, Vec::new()));
        } else {
            // In the smallest loop around it, which is an outer one.
            let around = inside[i]
                .iter()
                .copied()
                .min_by(|&a, &b| areas[a].total_cmp(&areas[b]));
            if let Some(r) = around.and_then(|a| region_of.get(&a).copied()) {
                if area2(&p) > 0.0 {
                    p.reverse();
                }
                regions[r].1.push(p);
            }
        }
    }
    regions
}

/// A loop without points repeated one after the other or lying on the line through their
/// neighbours (a cut across a flat face makes many).
fn simplify(mut p: Vec<(P2, P3)>) -> Vec<(P2, P3)> {
    let scale = p
        .iter()
        .fold(0.0f64, |m, q| m.max(q.0[0].abs()).max(q.0[1].abs()))
        .max(1e-12);
    loop {
        let n = p.len();
        if n < 3 {
            return p;
        }
        // Every other point at most, so that no two neighbours go in one pass.
        let mut drop = vec![false; n];
        let mut any = false;
        for k in 0..n {
            if k > 0 && drop[k - 1] || k == n - 1 && drop[0] {
                continue;
            }
            let (a, b, c) = (p[(k + n - 1) % n].0, p[k].0, p[(k + 1) % n].0);
            let turn = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if turn.abs() <= COLLINEAR * scale * scale {
                drop[k] = true;
                any = true;
            }
        }
        if !any {
            return p;
        }
        p = p
            .into_iter()
            .zip(drop)
            .filter_map(|(q, d)| (!d).then_some(q))
            .collect();
    }
}

/// The outer loop with each hole joined to it by a cut to a vertex it sees (Eberly's
/// method): one loop to clip ears from. A hole no vertex is found for is left out.
fn bridge(mut outer: Vec<(P2, P3)>, mut holes: Vec<Vec<(P2, P3)>>) -> Vec<(P2, P3)> {
    let rightmost = |h: &[(P2, P3)]| {
        (0..h.len())
            .max_by(|&a, &b| h[a].0[0].total_cmp(&h[b].0[0]))
            .unwrap_or(0)
    };
    holes.sort_by(|a, b| {
        let (xa, xb) = (a[rightmost(a)].0[0], b[rightmost(b)].0[0]);
        xb.total_cmp(&xa)
    });
    for hole in holes {
        let m = rightmost(&hole);
        let Some(v) = visible(&outer, hole[m].0) else {
            continue;
        };
        let mut joined = Vec::with_capacity(outer.len() + hole.len() + 2);
        joined.extend_from_slice(&outer[..=v]);
        joined.extend(hole[m..].iter().chain(&hole[..=m]).copied());
        joined.extend_from_slice(&outer[v..]);
        outer = joined;
    }
    outer
}

/// A vertex of `outer` that the point `m` (of a hole inside it) sees: where the ray from
/// `m` along +x first meets `outer`, or a reflex vertex in the way.
fn visible(outer: &[(P2, P3)], m: P2) -> Option<usize> {
    let n = outer.len();
    let mut best: Option<(f64, usize)> = None;
    for k in 0..n {
        let (a, b) = (outer[k].0, outer[(k + 1) % n].0);
        if (a[1] > m[1]) == (b[1] > m[1]) && a[1] != m[1] {
            continue;
        }
        let x = if a[1] == b[1] {
            a[0].max(b[0])
        } else {
            a[0] + (m[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        };
        if x < m[0] {
            continue;
        }
        // The edge's end further along x.
        let end = if a[0] >= b[0] { k } else { (k + 1) % n };
        if best.is_none_or(|(bx, _)| x < bx) {
            best = Some((x, end));
        }
    }
    let (x, p) = best?;
    let i = [x, m[1]];
    let pp = outer[p].0;
    // A reflex vertex inside the triangle m, i, p hides p: the one nearest the ray's
    // direction is seen.
    let mut seen = p;
    let mut least = f64::INFINITY;
    for k in 0..n {
        if k == p {
            continue;
        }
        let q = outer[k].0;
        let (prev, next) = (outer[(k + n - 1) % n].0, outer[(k + 1) % n].0);
        let reflex =
            (q[0] - prev[0]) * (next[1] - prev[1]) - (q[1] - prev[1]) * (next[0] - prev[0]) > 0.0;
        if reflex && q[0] >= m[0] && in_triangle(q, m, i, pp) {
            let angle = (q[1] - m[1]).abs().atan2(q[0] - m[0]);
            if angle < least {
                least = angle;
                seen = k;
            }
        }
    }
    Some(seen)
}

/// Whether `q` is inside the triangle `a`, `b`, `c` or on its sides.
fn in_triangle(q: P2, a: P2, b: P2, c: P2) -> bool {
    let side = |p: P2, r: P2| (r[0] - p[0]) * (q[1] - p[1]) - (r[1] - p[1]) * (q[0] - p[0]);
    let (s1, s2, s3) = (side(a, b), side(b, c), side(c, a));
    (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0)
}

/// The triangles of a counter-clockwise loop, by clipping ears: a corner that turns left
/// and holds no other vertex is cut off, until three are left. A loop with no ear left
/// (it crosses itself) gives the ears it had.
fn ear_clip(points: &[P2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::with_capacity(points.len().saturating_sub(2));
    let turn = |a: P2, b: P2, c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut k = 0;
    let mut since = 0;
    while left.len() > 3 {
        let n = left.len();
        let (ia, ib, ic) = (left[(k + n - 1) % n], left[k % n], left[(k + 1) % n]);
        let (a, b, c) = (points[ia], points[ib], points[ic]);
        let ear = turn(a, b, c) > 0.0
            && !left.iter().any(|&j| {
                let q = points[j];
                j != ia
                    && j != ib
                    && j != ic
                    && q != a
                    && q != b
                    && q != c
                    && in_triangle(q, a, b, c)
            });
        if ear {
            out.push([ia, ib, ic]);
            left.remove(k % n);
            since = 0;
            if k >= left.len() {
                k = 0;
            }
        } else {
            k = (k + 1) % n;
            since += 1;
            if since > n {
                // No ear in a whole turn: a corner of no area goes, else the loop is
                // given up.
                match (0..n).find(|&j| {
                    let (a, b, c) = (
                        points[left[(j + n - 1) % n]],
                        points[left[j]],
                        points[left[(j + 1) % n]],
                    );
                    turn(a, b, c) == 0.0
                }) {
                    Some(j) => {
                        left.remove(j);
                        since = 0;
                        k = 0;
                    }
                    None => return out,
                }
            }
        }
    }
    if let [a, b, c] = left[..]
        && turn(points[a], points[b], points[c]) > 0.0
    {
        out.push([a, b, c]);
    }
    out
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: P3) -> f64 {
    dot(a, a).sqrt()
}

fn to_f32(p: P3) -> [f32; 3] {
    p.map(|v| v as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed box `lo..hi` as six faces of two triangles each, wound counter-clockwise
    /// seen from outside, with its twelve edges.
    fn box_mesh(lo: P3, hi: P3) -> (Vec<FaceMesh>, Vec<Vec<[f32; 3]>>) {
        let corner = |i: usize| -> [f32; 3] {
            [
                if i & 1 == 0 { lo[0] } else { hi[0] } as f32,
                if i & 2 == 0 { lo[1] } else { hi[1] } as f32,
                if i & 4 == 0 { lo[2] } else { hi[2] } as f32,
            ]
        };
        // Each face as four corners, counter-clockwise from outside.
        let quads = [
            [0, 2, 3, 1], // −Z
            [4, 5, 7, 6], // +Z
            [0, 1, 5, 4], // −Y
            [2, 6, 7, 3], // +Y
            [0, 4, 6, 2], // −X
            [1, 3, 7, 5], // +X
        ];
        let faces = quads
            .iter()
            .map(|q| FaceMesh {
                positions: q.iter().map(|&i| corner(i)).collect(),
                triangles: vec![[0, 1, 2], [0, 2, 3]],
            })
            .collect();
        let edges = [
            (0, 1),
            (2, 3),
            (4, 5),
            (6, 7),
            (0, 2),
            (1, 3),
            (4, 6),
            (5, 7),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ]
        .iter()
        .map(|&(a, b)| vec![corner(a), corner(b)])
        .collect();
        (faces, edges)
    }

    fn area(face: &FaceMesh) -> f64 {
        face.triangles
            .iter()
            .map(|t| {
                let p = t.map(|i| face.positions[i as usize].map(f64::from));
                0.5 * norm(cross(sub(p[1], p[0]), sub(p[2], p[0])))
            })
            .sum()
    }

    #[test]
    fn a_box_cut_across_keeps_one_side_and_closes_it() {
        let (faces, edges) = box_mesh([0.0; 3], [10.0, 4.0, 2.0]);
        let cut = cut_mesh(&faces, &edges, [6.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert_eq!(cut.open, 0);
        assert!((cut.cap_area - 8.0).abs() < 1e-6, "{}", cut.cap_area);
        assert!((area(&cut.cap) - 8.0).abs() < 1e-6);
        // The kept faces: −X whole (8), the four sides 6 long, +X gone.
        let kept: f64 = cut.faces.iter().map(area).sum();
        assert!(
            (kept - (8.0 + 6.0 * (4.0 + 4.0 + 2.0 + 2.0))).abs() < 1e-5,
            "{kept}"
        );
        assert!(cut.faces[5].triangles.is_empty());
        let all = cut
            .faces
            .iter()
            .flat_map(|f| &f.positions)
            .chain(&cut.cap.positions);
        assert!(all.into_iter().all(|p| p[0] <= 6.0 + 1e-5));
        // The cap faces the side taken away.
        for t in &cut.cap.triangles {
            let p = t.map(|i| cut.cap.positions[i as usize].map(f64::from));
            assert!(cross(sub(p[1], p[0]), sub(p[2], p[0]))[0] > 0.0);
        }
        // Edges stop at the plane; the outline closes around the cut.
        assert!(cut.edges.iter().flatten().all(|p| p[0] <= 6.0 + 1e-5));
        let outline = cut.edges.last().unwrap();
        assert_eq!(outline.first(), outline.last());
    }

    #[test]
    fn a_plane_that_misses_leaves_the_solid_whole_or_takes_it_all() {
        let (faces, edges) = box_mesh([0.0; 3], [10.0, 4.0, 2.0]);
        let whole = cut_mesh(&faces, &edges, [20.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert_eq!(whole.faces, faces);
        assert!(whole.cap.triangles.is_empty() && whole.cap_area == 0.0);
        let gone = cut_mesh(&faces, &edges, [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(gone.faces.iter().all(|f| f.triangles.is_empty()));
        assert!(gone.edges.is_empty() && gone.cap.triangles.is_empty());
    }

    #[test]
    fn a_hollow_section_is_filled_around_its_hole() {
        // A square tube: the box 0..10 around the box 3..7 (in X and Y), its inner faces
        // turned inwards, cut across Z.
        let (outer, _) = box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 6.0]);
        let (mut inner, _) = box_mesh([3.0, 3.0, -1.0], [7.0, 7.0, 7.0]);
        for f in &mut inner {
            for t in &mut f.triangles {
                t.swap(1, 2);
            }
        }
        // Only the tube's walls: the inner box's ends are outside the outer box's.
        let faces: Vec<FaceMesh> = outer
            .into_iter()
            .chain(inner.into_iter().skip(2).collect::<Vec<_>>())
            .collect();
        let cut = cut_mesh(&faces, &[], [0.0, 0.0, 3.0], [0.0, 0.0, 1.0]);
        assert_eq!(cut.open, 0);
        assert!(
            (cut.cap_area - (100.0 - 16.0)).abs() < 1e-6,
            "{}",
            cut.cap_area
        );
        // Nothing of the cap is in the hole.
        for t in &cut.cap.triangles {
            let p = t.map(|i| cut.cap.positions[i as usize].map(f64::from));
            let c = [
                (p[0][0] + p[1][0] + p[2][0]) / 3.0,
                (p[0][1] + p[1][1] + p[2][1]) / 3.0,
            ];
            assert!(
                !(c[0] > 3.0 && c[0] < 7.0 && c[1] > 3.0 && c[1] < 7.0),
                "{c:?}"
            );
        }
    }

    #[test]
    fn ears_fill_a_concave_loop() {
        // An L: area 3.
        let l: Vec<P2> = vec![
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 2.0],
            [0.0, 2.0],
        ];
        let tris = ear_clip(&l);
        assert_eq!(tris.len(), 4);
        let area: f64 = tris
            .iter()
            .map(|t| {
                let (a, b, c) = (l[t[0]], l[t[1]], l[t[2]]);
                0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
            })
            .sum();
        assert!((area - 3.0).abs() < 1e-12, "{area}");
    }

    #[test]
    fn a_mesh_with_a_gap_leaves_its_chain_open() {
        let (mut faces, edges) = box_mesh([0.0; 3], [10.0, 4.0, 2.0]);
        faces.remove(2);
        let cut = cut_mesh(&faces, &edges, [6.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert_eq!(cut.open, 1);
        assert!(cut.cap.triangles.is_empty());
    }
}
