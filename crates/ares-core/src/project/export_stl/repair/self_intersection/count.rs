//! CGAL `PMP::self_intersections` pair counting
//! (`Polygon_mesh_processing/self_intersections.h:215-305,340-522`).

use std::ops::Range;

use super::{Face, Point, orient2d_sign, orient3d_sign, projection_axes};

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
    [(0, 1), (1, 2), (0, 2)]
        .into_iter()
        .all(|(u, v)| orient2d_sign(a, b, c, u, v) == 0)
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

fn coplanar_orientation(p: Point, q: Point, r: Point, s: Point) -> i32 {
    for (u, v) in [(0, 1), (1, 2), (0, 2)] {
        let first = orient2d_sign(p, q, r, u, v);
        if first != 0 {
            return first * orient2d_sign(p, q, s, u, v);
        }
    }
    0
}

fn same_side_or_zero(signs: [i32; 3]) -> bool {
    signs.iter().all(|&s| s >= 0) || signs.iter().all(|&s| s <= 0)
}

fn strictly_same_side(signs: [i32; 3]) -> bool {
    signs.iter().all(|&s| s > 0) || signs.iter().all(|&s| s < 0)
}

fn point_in_triangle_2d(p: Point, [a, b, c]: [Point; 3], u: usize, v: usize) -> bool {
    same_side_or_zero([
        orient2d_sign(a, b, p, u, v),
        orient2d_sign(b, c, p, u, v),
        orient2d_sign(c, a, p, u, v),
    ])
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
    let (u, v) = projection_axes(t1);
    if t2.iter().any(|&p| point_in_triangle_2d(p, t1, u, v))
        || t1.iter().any(|&p| point_in_triangle_2d(p, t2, u, v))
    {
        return true;
    }
    (0..3).any(|i| {
        (0..3).any(|j| segments_2d([t1[i], t1[(i + 1) % 3]], [t2[j], t2[(j + 1) % 3]], u, v))
    })
}

fn segment_triangle(p: Point, q: Point, tri: [Point; 3]) -> bool {
    let [a, b, c] = tri;
    let sp = orient3d_sign(a, b, c, p);
    let sq = orient3d_sign(a, b, c, q);
    let (u, v) = projection_axes(tri);
    if sp == 0 && sq == 0 {
        return point_in_triangle_2d(p, tri, u, v)
            || point_in_triangle_2d(q, tri, u, v)
            || (0..3).any(|i| segments_2d([p, q], [tri[i], tri[(i + 1) % 3]], u, v));
    }
    if sp == 0 {
        return point_in_triangle_2d(p, tri, u, v);
    }
    if sq == 0 {
        return point_in_triangle_2d(q, tri, u, v);
    }
    if sp == sq {
        return false;
    }
    same_side_or_zero([
        orient3d_sign(p, q, a, b),
        orient3d_sign(p, q, b, c),
        orient3d_sign(p, q, c, a),
    ])
}

fn triangles_intersect(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let s = t2.map(|p| orient3d_sign(t1[0], t1[1], t1[2], p));
    if s.iter().all(|&o| o == 0) {
        return coplanar_intersect(t1, t2);
    }
    if strictly_same_side(s) {
        return false;
    }
    let r = t1.map(|p| orient3d_sign(t2[0], t2[1], t2[2], p));
    if strictly_same_side(r) {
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
        return orient3d_sign(p[0], p[1], p[2], p[3]) == 0
            && coplanar_orientation(p[0], p[1], p[2], p[3]) > 0;
    }
    let shared = f
        .iter()
        .enumerate()
        .find_map(|(i, &a)| g.iter().position(|&b| b == a).map(|j| (i, j)));
    if let Some((i, j)) = shared {
        let s1 = [t1[(i + 1) % 3], t1[(i + 2) % 3]];
        let s2 = [t2[(j + 1) % 3], t2[(j + 2) % 3]];
        return segment_triangle(s2[0], s2[1], t1) || segment_triangle(s1[0], s1[1], t2);
    }
    triangles_intersect(t1, t2)
}

fn argmax3(span: [f32; 3]) -> usize {
    let mut best = 0usize;
    for (index, &value) in span.iter().enumerate().skip(1) {
        if value > span[best] {
            best = index;
        }
    }
    best
}

fn record_hit(hit: &mut [bool], (i, j): (usize, usize), data: (&[Point], &[Face], &[usize])) {
    let (vertices, faces, face_ids) = data;
    if j > i && faces_intersect(vertices, faces[face_ids[i]], faces[face_ids[j]]) {
        hit[i] = true;
        hit[j] = true;
    }
}

struct Node {
    bounds: Box3,
    left: Option<usize>,
    right: Option<usize>,
    range: Range<usize>,
}

struct Bvh {
    boxes: Vec<Box3>,
    nodes: Vec<Node>,
    root: Option<usize>,
}

impl Bvh {
    fn build_range(&mut self, order: &mut [usize], start: usize) -> usize {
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
            left: None,
            right: None,
            range: start..start + order.len(),
        });
        if order.len() > 8 {
            let span = [
                bounds.1[0] - bounds.0[0],
                bounds.1[1] - bounds.0[1],
                bounds.1[2] - bounds.0[2],
            ];
            let axis = argmax3(span);
            let mid = order.len() / 2;
            let boxes = &self.boxes;
            order.select_nth_unstable_by(mid, |&a, &b| {
                let ca = (boxes[a].0[axis] + boxes[a].1[axis]) * 0.5;
                let cb = (boxes[b].0[axis] + boxes[b].1[axis]) * 0.5;
                ca.total_cmp(&cb)
            });
            let left = self.build_range(&mut order[..mid], start);
            let right = self.build_range(&mut order[mid..], start + mid);
            self.nodes[idx].left = Some(left);
            self.nodes[idx].right = Some(right);
        }
        idx
    }

    fn build(&mut self, order: &mut [usize]) {
        self.root = (!order.is_empty()).then(|| self.build_range(order, 0));
    }

    fn query_leaf(
        &self,
        order: &[usize],
        range: Range<usize>,
        query: Box3,
        out: &mut impl FnMut(usize),
    ) {
        for &i in &order[range] {
            if overlaps(self.boxes[i], query) {
                out(i);
            }
        }
    }

    fn query_node(&self, node: usize, order: &[usize], query: Box3, out: &mut impl FnMut(usize)) {
        let n = &self.nodes[node];
        if !overlaps(n.bounds, query) {
            return;
        }
        if let Some(left) = n.left {
            self.query_node(left, order, query, out);
            self.query_node(n.right.expect("two children"), order, query, out);
        } else {
            self.query_leaf(order, n.range.clone(), query, out);
        }
    }
}

/// Distinct faces involved in a CGAL self-intersection pair.
pub(crate) fn intersecting_face_set(vertices: &[Point], faces: &[Face]) -> Vec<usize> {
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
    if !face_ids.is_empty() {
        let mut bvh = Bvh {
            boxes,
            nodes: Vec::new(),
            root: None,
        };
        let mut order: Vec<usize> = (0..bvh.boxes.len()).collect();
        bvh.build(&mut order);
        let mut hit = vec![false; bvh.boxes.len()];
        let root = bvh.root.expect("non-empty tree");
        for i in 0..bvh.boxes.len() {
            let query = bvh.boxes[i];
            bvh.query_node(root, &order, query, &mut |j| {
                record_hit(&mut hit, (i, j), (vertices, faces, &face_ids));
            });
        }
        for (i, &face) in face_ids.iter().enumerate() {
            if hit[i] {
                involved[face] = true;
            }
        }
    }
    involved
        .into_iter()
        .enumerate()
        .filter_map(|(index, hit)| hit.then_some(index))
        .collect()
}
