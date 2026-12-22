//! Deterministic side-of-closed-shell test matching CGAL
//! `Side_of_triangle_mesh` (`MeshRepair.cpp:955`), over exact f64
//! orientation predicates with deterministic generic-ray retries.

use super::super::self_intersection::exact::{
    exact_orient2d_f64, exact_orient3d_dir_f64, exact_orient3d_f64,
};
use super::{Face, Vertex};

type Point = [f64; 3];

#[derive(Clone, Copy)]
struct Triangle {
    a: Point,
    b: Point,
    c: Point,
    projection: Option<(usize, usize)>,
}

fn sign_of(value: f64) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

fn subtract(p: Point, q: Point) -> Point {
    [q[0] - p[0], q[1] - p[1], q[2] - p[2]]
}

fn filtered_det3(u: Point, v: Point, w: Point) -> Option<i32> {
    let value = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    let perm = (u[0] * v[1] * w[2]).abs()
        + (u[0] * v[2] * w[1]).abs()
        + (u[1] * v[0] * w[2]).abs()
        + (u[1] * v[2] * w[0]).abs()
        + (u[2] * v[0] * w[1]).abs()
        + (u[2] * v[1] * w[0]).abs();
    (value.abs() > perm * f64::EPSILON * 65536.0).then(|| sign_of(value))
}

fn orient3d(a: Point, b: Point, c: Point, d: Point) -> i32 {
    filtered_det3(subtract(a, b), subtract(a, c), subtract(a, d))
        .unwrap_or_else(|| exact_orient3d_f64(a, b, c, d))
}

fn orient3d_dir(a: Point, b: Point, c: Point, d: Point) -> i32 {
    filtered_det3(subtract(a, b), subtract(a, c), d)
        .unwrap_or_else(|| exact_orient3d_dir_f64(a, b, c, d))
}

fn orient2d(a: Point, b: Point, p: Point, (i, j): (usize, usize)) -> i32 {
    let u = b[i] - a[i];
    let v = b[j] - a[j];
    let x = p[i] - a[i];
    let y = p[j] - a[j];
    let value = u * y - v * x;
    let perm = (u * y).abs() + (v * x).abs();
    if value.abs() > perm * f64::EPSILON * 65536.0 {
        sign_of(value)
    } else {
        exact_orient2d_f64([a[i], a[j]], [b[i], b[j]], [p[i], p[j]])
    }
}

fn projection(a: Point, b: Point, c: Point) -> Option<(usize, usize)> {
    [(0, 1), (0, 2), (1, 2)]
        .into_iter()
        .find(|&(i, j)| orient2d(a, b, c, (i, j)) != 0)
}

fn on_segment(p: Point, a: Point, b: Point) -> bool {
    [(0, 1), (0, 2), (1, 2)]
        .iter()
        .all(|&(i, j)| exact_orient2d_f64([a[i], a[j]], [b[i], b[j]], [p[i], p[j]]) == 0)
        && (0..3).all(|k| {
            let lo = a[k].min(b[k]);
            let hi = a[k].max(b[k]);
            lo <= p[k] && p[k] <= hi
        })
}

fn on_boundary(triangle: &Triangle, p: Point) -> bool {
    let Triangle {
        a,
        b,
        c,
        projection,
    } = *triangle;
    if orient3d(a, b, c, p) != 0 {
        return false;
    }
    let Some(axes) = projection else {
        return on_segment(p, a, b) || on_segment(p, b, c) || on_segment(p, c, a);
    };
    let s1 = orient2d(a, b, p, axes);
    let s2 = orient2d(b, c, p, axes);
    let s3 = orient2d(c, a, p, axes);
    (s1 >= 0 && s2 >= 0 && s3 >= 0) || (s1 <= 0 && s2 <= 0 && s3 <= 0)
}

/// Intersects a forward ray with a triangle interior; `None` marks a
/// degenerate projection, edge/vertex hit, or coplanar ray so the
/// caller retries with another deterministic direction.
fn ray_hit(triangle: &Triangle, p: Point, d: Point) -> Option<bool> {
    let Triangle { a, b, c, .. } = *triangle;
    let plane_d = orient3d_dir(a, b, c, d);
    let plane_o = orient3d(a, b, c, p);
    if plane_d == 0 {
        return (plane_o != 0).then_some(false);
    }
    if plane_o == 0 || (plane_o > 0) == (plane_d > 0) {
        return Some(false);
    }
    for (u, v) in [(a, b), (b, c), (c, a)] {
        let side = orient3d_dir(u, v, p, d);
        if side == 0 {
            return None;
        }
        if (side > 0) != (plane_d > 0) {
            return Some(false);
        }
    }
    Some(true)
}

fn cast_ray(triangles: &[Triangle], p: Point, d: Point) -> Option<bool> {
    let mut inside = false;
    for triangle in triangles {
        if ray_hit(triangle, p, d)? {
            inside = !inside;
        }
    }
    Some(inside)
}

/// True only for CGAL `ON_BOUNDED_SIDE`; `ON_BOUNDARY` is not inside.
pub(super) fn bounded_side(sample: [f64; 3], vertices: &[Vertex], faces: &[Face]) -> bool {
    let points: Vec<Point> = vertices.iter().map(|point| point.map(f64::from)).collect();
    let mut triangles = Vec::with_capacity(faces.len());
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    for &[ia, ib, ic] in faces {
        let (a, b, c) = (points[ia], points[ib], points[ic]);
        min_z = min_z.min(a[2]).min(b[2]).min(c[2]);
        max_z = max_z.max(a[2]).max(b[2]).max(c[2]);
        let projection = projection(a, b, c);
        let triangle = Triangle {
            a,
            b,
            c,
            projection,
        };
        if on_boundary(&triangle, sample) {
            return false;
        }
        if projection.is_some() {
            triangles.push(triangle);
        }
    }
    let vertical = if 2.0 * sample[2] < min_z + max_z {
        [0.0, 0.0, -1.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let mut attempt = 0usize;
    loop {
        let direction = if attempt == 0 {
            vertical
        } else {
            let t = attempt as f64;
            [1.0, t, t * t]
        };
        if let Some(inside) = cast_ray(&triangles, sample, direction) {
            return inside;
        }
        attempt += 1;
    }
}
