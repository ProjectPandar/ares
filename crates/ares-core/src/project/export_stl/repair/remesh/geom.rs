//! Exact EPICK-style geometry for the remesher's f64 coordinates.

use super::super::self_intersection::exact::{exact_orient2d_f64, exact_orient3d_f64};
use super::super::self_intersection::exact_distance::exact_collinear_f64;
use super::mesh::Mesh;

pub(super) type Point = [f64; 3];
pub(super) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(super) fn scale(a: Point, s: f64) -> Point {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(super) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(super) fn squared_distance(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    dot(d, d)
}
pub(super) fn orient3d(a: Point, b: Point, c: Point, d: Point) -> i32 {
    exact_orient3d_f64(a, b, c, d)
}

pub(super) fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> i32 {
    exact_orient2d_f64(a, b, c)
}

pub(super) fn collinear(a: Point, b: Point, c: Point) -> bool {
    exact_collinear_f64(a, b, c)
}

pub(super) fn coplanar_orientation(a: Point, b: Point, c: Point, d: Point) -> i32 {
    for (u, v) in [(0, 1), (1, 2), (0, 2)] {
        let first = orient2d([a[u], a[v]], [b[u], b[v]], [c[u], c[v]]);
        if first != 0 {
            return first * orient2d([a[u], a[v]], [b[u], b[v]], [d[u], d[v]]);
        }
    }
    0
}

pub(super) fn approximate_angle(p: Point, q: Point, r: Point) -> f64 {
    let u = sub(p, q);
    let v = sub(r, q);
    let product = (dot(u, u) * dot(v, v)).sqrt();
    if product == 0.0 {
        return 0.0;
    }
    let cosine = (dot(u, v) / product).clamp(-1.0, 1.0);
    cosine.acos() * 180.0 / std::f64::consts::PI
}

pub(super) fn point_in_triangle_2d(p: [f64; 2], [a, b, c]: [[f64; 2]; 3]) -> bool {
    let s = [orient2d(a, b, p), orient2d(b, c, p), orient2d(c, a, p)];
    s.iter().all(|&x| x >= 0) || s.iter().all(|&x| x <= 0)
}

pub(super) fn on_segment_2d(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

pub(super) fn segments_2d(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o1 = orient2d(a, b, c);
    let o2 = orient2d(a, b, d);
    let o3 = orient2d(c, d, a);
    let o4 = orient2d(c, d, b);
    if o1 == 0 && on_segment_2d(a, b, c) {
        return true;
    }
    if o2 == 0 && on_segment_2d(a, b, d) {
        return true;
    }
    if o3 == 0 && on_segment_2d(c, d, a) {
        return true;
    }
    if o4 == 0 && on_segment_2d(c, d, b) {
        return true;
    }
    let opposite = |x: i32, y: i32| (x > 0 && y < 0) || (x < 0 && y > 0);
    opposite(o1, o2) && opposite(o3, o4)
}

pub(super) fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    if a == b {
        return point_on_segment(c, d, a);
    }
    if c == d {
        return point_on_segment(a, b, c);
    }
    if orient3d(a, b, c, d) != 0 {
        return false;
    }
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ad = sub(d, a);
    let mut normal = cross(ab, ac);
    if normal == [0.0; 3] {
        normal = cross(ab, ad);
    }
    if normal == [0.0; 3] {
        let axis = (1..3).fold(0usize, |best, i| {
            if ab[i].abs() > ab[best].abs() {
                i
            } else {
                best
            }
        });
        let lo = a[axis].min(b[axis]);
        let hi = a[axis].max(b[axis]);
        let clo = c[axis].min(d[axis]);
        let chi = c[axis].max(d[axis]);
        return lo <= chi && clo <= hi;
    }
    let drop = (1..3).fold(0usize, |best, i| {
        if normal[i].abs() > normal[best].abs() {
            i
        } else {
            best
        }
    });
    let axes: Vec<usize> = (0..3).filter(|&k| k != drop).collect();
    let (u, v) = (axes[0], axes[1]);
    segments_2d([a[u], a[v]], [b[u], b[v]], [c[u], c[v]], [d[u], d[v]])
}

fn point_on_segment(a: Point, b: Point, p: Point) -> bool {
    if cross(sub(b, a), sub(p, a)) != [0.0; 3] {
        return false;
    }
    (0..3).all(|k| p[k] >= a[k].min(b[k]) - 1e-12 && p[k] <= a[k].max(b[k]) + 1e-12)
}

pub(super) fn is_degenerate_face(mesh: &Mesh, f: usize) -> bool {
    let h = mesh.halfedge(f);
    collinear(
        mesh.points[mesh.source(h)],
        mesh.points[mesh.target(h)],
        mesh.points[mesh.target(mesh.next(h))],
    )
}
