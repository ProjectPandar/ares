//! CGAL `PMP::self_intersections` pair counting
//! (`Polygon_mesh_processing/self_intersections.h:215-305,340-522`).

use std::cmp::Ordering;

use super::{Face, Point, axes, dominant_axis, orient2d_sign, orient3d_sign, properly_intersect};

type Box3 = ([f32; 3], [f32; 3]);

fn face_box(vertices: &[Point], face: Face) -> Box3 {
    let [a, b, c] = face.map(|i| vertices[i]);
    let lo = [
        a[0].min(b[0]).min(c[0]),
        a[1].min(b[1]).min(c[1]),
        a[2].min(b[2]).min(c[2]),
    ];
    let hi = [
        a[0].max(b[0]).max(c[0]),
        a[1].max(b[1]).max(c[1]),
        a[2].max(b[2]).max(c[2]),
    ];
    (lo, hi)
}

fn overlaps(a: Box3, b: Box3) -> bool {
    a.0[0] <= b.1[0]
        && b.0[0] <= a.1[0]
        && a.0[1] <= b.1[1]
        && b.0[1] <= a.1[1]
        && a.0[2] <= b.1[2]
        && b.0[2] <= a.1[2]
}

fn collinear(a: Point, b: Point, c: Point) -> bool {
    let u = |p: Point, q: Point| {
        [
            f64::from(p[0] - q[0]),
            f64::from(p[1] - q[1]),
            f64::from(p[2] - q[2]),
        ]
    };
    let (u, v) = (u(b, a), u(c, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    n == [0.0; 3]
}

fn shared_edge(f: Face, g: Face) -> Option<[usize; 4]> {
    for (i, &a) in f.iter().enumerate() {
        let b = f[(i + 1) % 3];
        let c = f[(i + 2) % 3];
        for (j, &v) in g.iter().enumerate() {
            if v == b && g[(j + 1) % 3] == a {
                return Some([a, b, c, g[(j + 2) % 3]]);
            }
        }
    }
    None
}

fn orientation2(p: Point, q: Point, r: Point, u: usize, v: usize) -> i32 {
    orient2d_sign(p, q, r, u, v)
}

fn coplanar_orientation(p: Point, q: Point, r: Point, s: Point) -> i32 {
    for (u, v) in [(0, 1), (1, 2), (0, 2)] {
        let first = orientation2(p, q, r, u, v);
        if first != 0 {
            return first * orientation2(p, q, s, u, v);
        }
    }
    0
}

fn point_in_triangle_2d(p: Point, [a, b, c]: [Point; 3], u: usize, v: usize) -> bool {
    let signs = [
        orient2d_sign(a, b, p, u, v),
        orient2d_sign(b, c, p, u, v),
        orient2d_sign(c, a, p, u, v),
    ];
    signs.iter().all(|&s| s >= 0) || signs.iter().all(|&s| s <= 0)
}

fn on_segment_2d(a: Point, b: Point, p: Point, u: usize, v: usize) -> bool {
    p[u] >= a[u].min(b[u])
        && p[u] <= a[u].max(b[u])
        && p[v] >= a[v].min(b[v])
        && p[v] <= a[v].max(b[v])
}

fn segments_2d(a: [Point; 2], b: [Point; 2], u: usize, v: usize) -> bool {
    let (a, b, c, d) = (a[0], a[1], b[0], b[1]);
    let o1 = orient2d_sign(a, b, c, u, v);
    let o2 = orient2d_sign(a, b, d, u, v);
    let o3 = orient2d_sign(c, d, a, u, v);
    let o4 = orient2d_sign(c, d, b, u, v);
    if o1 == 0 && on_segment_2d(a, b, c, u, v) {
        return true;
    }
    if o2 == 0 && on_segment_2d(a, b, d, u, v) {
        return true;
    }
    if o3 == 0 && on_segment_2d(c, d, a, u, v) {
        return true;
    }
    if o4 == 0 && on_segment_2d(c, d, b, u, v) {
        return true;
    }
    let opposite = |a: i32, b: i32| (a > 0 && b < 0) || (a < 0 && b > 0);
    opposite(o1, o2) && opposite(o3, o4)
}

fn coplanar_intersect(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let (u, v) = axes(dominant_axis(t1));
    for p in t2 {
        if point_in_triangle_2d(p, t1, u, v) {
            return true;
        }
    }
    for p in t1 {
        if point_in_triangle_2d(p, t2, u, v) {
            return true;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            if segments_2d([t1[i], t1[(i + 1) % 3]], [t2[j], t2[(j + 1) % 3]], u, v) {
                return true;
            }
        }
    }
    false
}

fn segment_triangle(p: Point, q: Point, tri: [Point; 3]) -> bool {
    let [a, b, c] = tri;
    let sp = orient3d_sign(a, b, c, p);
    let sq = orient3d_sign(a, b, c, q);
    if sp == 0 && sq == 0 {
        let (u, v) = axes(dominant_axis(tri));
        if point_in_triangle_2d(p, tri, u, v) || point_in_triangle_2d(q, tri, u, v) {
            return true;
        }
        return (0..3).any(|i| segments_2d([p, q], [tri[i], tri[(i + 1) % 3]], u, v));
    }
    if sp == 0 {
        let (u, v) = axes(dominant_axis(tri));
        return point_in_triangle_2d(p, tri, u, v);
    }
    if sq == 0 {
        let (u, v) = axes(dominant_axis(tri));
        return point_in_triangle_2d(q, tri, u, v);
    }
    if sp == sq {
        return false;
    }
    let signs = [
        orient3d_sign(p, q, a, b),
        orient3d_sign(p, q, b, c),
        orient3d_sign(p, q, c, a),
    ];
    signs.iter().all(|&s| s >= 0) || signs.iter().all(|&s| s <= 0)
}

fn triangles_intersect(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let s = t2.map(|p| orient3d_sign(t1[0], t1[1], t1[2], p));
    if s.iter().all(|&o| o == 0) {
        return coplanar_intersect(t1, t2);
    }
    if s.iter().all(|&o| o > 0) || s.iter().all(|&o| o < 0) {
        return false;
    }
    let r = t1.map(|p| orient3d_sign(t2[0], t2[1], t2[2], p));
    if r.iter().all(|&o| o > 0) || r.iter().all(|&o| o < 0) {
        return false;
    }
    (0..3).any(|i| segment_triangle(t1[i], t1[(i + 1) % 3], t2))
        || (0..3).any(|i| segment_triangle(t2[i], t2[(i + 1) % 3], t1))
}

/// `do_faces_intersect` from `PMP/self_intersections.h:215-305`.
fn faces_intersect(vertices: &[Point], f: Face, g: Face) -> bool {
    let t1 = f.map(|i| vertices[i]);
    let t2 = g.map(|i| vertices[i]);
    if let Some([v0, v1, v2, v3]) = shared_edge(f, g) {
        let p = [v0, v1, v2, v3].map(|i| vertices[i]);
        let res = orient3d_sign(p[0], p[1], p[2], p[3]) == 0
            && coplanar_orientation(p[0], p[1], p[2], p[3]) > 0;
        if std::env::var_os("ARES_SI_DEBUG").is_some() {
            eprintln!("EDGE res={}", res);
        }
        return res;
    }
    let shared = f
        .iter()
        .enumerate()
        .find_map(|(i, &a)| g.iter().position(|&b| b == a).map(|j| (i, j)));
    if let Some((i, j)) = shared {
        let s1 = [t1[(i + 1) % 3], t1[(i + 2) % 3]];
        let s2 = [t2[(j + 1) % 3], t2[(j + 2) % 3]];
        let x = segment_triangle(s2[0], s2[1], t1) || segment_triangle(s1[0], s1[1], t2);
        if std::env::var_os("ARES_SI_DEBUG").is_some() {
            eprintln!("SHARED res={}", x);
        }
        return x;
    }
    let res = triangles_intersect(t1, t2);
    if std::env::var_os("ARES_SI_DEBUG").is_some() {
        eprintln!(
            "TRI res={} s={:?} {:?} {:?} {:?}",
            res,
            t2.map(|p| orient3d_sign(t1[0], t1[1], t1[2], p)),
            t1.map(|p| orient3d_sign(t2[0], t2[1], t2[2], p)),
            coplanar_intersect(t1, t2),
            (0..3).any(|i| segment_triangle(t1[i], t1[(i + 1) % 3], t2))
                || (0..3).any(|i| segment_triangle(t2[i], t2[(i + 1) % 3], t1))
        );
    }
    res
}

struct Node {
    bounds: Box3,
    left: i32,
    right: i32,
    start: usize,
    end: usize,
}

struct Bvh {
    boxes: Vec<Box3>,
    nodes: Vec<Node>,
    root: i32,
}

impl Bvh {
    fn build_range(&mut self, order: &mut [usize], start: usize) -> i32 {
        let mut bounds = self.boxes[order[0]];
        for &i in order.iter() {
            let o = self.boxes[i];
            for k in 0..3 {
                bounds.0[k] = bounds.0[k].min(o.0[k]);
                bounds.1[k] = bounds.1[k].max(o.1[k]);
            }
        }
        let idx = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            left: -1,
            right: -1,
            start,
            end: start + order.len(),
        });
        if order.len() > 8 {
            let axis = (0..3)
                .max_by(|&a, &b| {
                    (bounds.1[a] - bounds.0[a])
                        .partial_cmp(&(bounds.1[b] - bounds.0[b]))
                        .unwrap_or(Ordering::Equal)
                })
                .unwrap_or(0);
            let mid = order.len() / 2;
            let boxes = &self.boxes;
            order.select_nth_unstable_by(mid, |&a, &b| {
                let ca = (boxes[a].0[axis] + boxes[a].1[axis]) * 0.5;
                let cb = (boxes[b].0[axis] + boxes[b].1[axis]) * 0.5;
                ca.partial_cmp(&cb).unwrap_or(Ordering::Equal)
            });
            let left = self.build_range(&mut order[..mid], start);
            let right = self.build_range(&mut order[mid..], start + mid);
            self.nodes[idx].left = left;
            self.nodes[idx].right = right;
        }
        idx as i32
    }

    fn build(&mut self, order: &mut [usize]) {
        self.root = -1;
        if !order.is_empty() {
            self.root = self.build_range(order, 0);
        }
    }

    fn query_leaf(
        &self,
        order: &[usize],
        range: std::ops::Range<usize>,
        query: Box3,
        out: &mut impl FnMut(usize),
    ) {
        for &i in &order[range] {
            if overlaps(self.boxes[i], query) {
                out(i);
            }
        }
    }

    fn query_node(&self, node: i32, order: &[usize], query: Box3, out: &mut impl FnMut(usize)) {
        let n = &self.nodes[node as usize];
        if !overlaps(n.bounds, query) {
            return;
        }
        if n.left < 0 {
            self.query_leaf(order, n.start..n.end, query, out);
        } else {
            self.query_node(n.left, order, query, out);
            self.query_node(n.right, order, query, out);
        }
    }
}

fn pair_intersects(
    vertices: &[Point],
    faces: &[Face],
    face_ids: &[usize],
    i: usize,
    j: usize,
) -> bool {
    let fi = faces[face_ids[i]];
    let fj = faces[face_ids[j]];
    let a = faces_intersect(vertices, fi, fj);
    let b = properly_intersect(vertices, fi, fj);
    if (a || b) && std::env::var_os("ARES_SI_DEBUG").is_some() {
        eprintln!(
            "SIP {} {} a={} b={} {:?} {:?}",
            face_ids[i],
            face_ids[j],
            a,
            b,
            fi.map(|k| vertices[k]),
            fj.map(|k| vertices[k])
        );
    }
    a || b
}

/// Count distinct faces involved in a CGAL self-intersection pair.
pub(crate) fn intersecting_faces(vertices: &[Point], faces: &[Face]) -> usize {
    let mut involved = vec![false; faces.len()];
    let mut face_ids = Vec::with_capacity(faces.len());
    let mut boxes = Vec::with_capacity(faces.len());
    for (index, &face) in faces.iter().enumerate() {
        let [a, b, c] = face.map(|i| vertices[i]);
        if collinear(a, b, c) {
            involved[index] = true;
            continue;
        }
        face_ids.push(index);
        boxes.push(face_box(vertices, face));
    }
    if face_ids.is_empty() {
        return involved.iter().filter(|&&x| x).count();
    }
    let mut bvh = Bvh {
        boxes: boxes.clone(),
        nodes: Vec::new(),
        root: -1,
    };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    bvh.build(&mut order);
    let mut hit = vec![false; boxes.len()];
    for i in 0..boxes.len() {
        let query = boxes[i];
        bvh.query_node(bvh.root, &order, query, &mut |j| {
            if j > i && pair_intersects(vertices, faces, &face_ids, i, j) {
                hit[i] = true;
                hit[j] = true;
            }
        });
    }
    for (i, &face) in face_ids.iter().enumerate() {
        if hit[i] {
            involved[face] = true;
        }
    }
    involved.iter().filter(|&&x| x).count()
}
