//! Exact triangle-triangle predicates for closed shells.
//!
//! CGAL `PMP::self_intersections` (`MeshRepair.cpp:850-874`) decides pairs
//! with the EPICK kernel: exact orientation predicates. `properly_intersect`
//! remains the strict crossing predicate used for shell classification;
//! `count::intersecting_faces` follows CGAL's `do_faces_intersect`,
//! including shared-edge/vertex and boundary contacts, over an AABB tree.

pub(super) mod exact;
pub(super) mod exact_distance;
mod exact_i128;

type Point = [f64; 3];
type Face = [usize; 3];

pub(super) mod count;

pub(super) fn properly_intersect(vertices: &[Point], a: Face, b: Face) -> bool {
    let t = |f: Face| [vertices[f[0]], vertices[f[1]], vertices[f[2]]];
    let (t1, t2) = (t(a), t(b));
    let s1 = [0, 1, 2].map(|i| orient3d_sign(t2[0], t2[1], t2[2], t1[i]));
    let s2 = [0, 1, 2].map(|i| orient3d_sign(t1[0], t1[1], t1[2], t2[i]));
    if s1.iter().all(|&s| s == 0) && s2.iter().all(|&s| s == 0) {
        return coplanar_overlap(t1, t2);
    }
    // Proper edge piercing: edge endpoints strictly on opposite sides of
    // the other plane, and the other triangle's vertices strictly on one
    // side of the three planes through the edge line and each vertex.
    for edge in 0..3 {
        let next = (edge + 1) % 3;
        if s2[edge] * s2[next] < 0 && same_strict_signs(t2[edge], t2[next], t1[0], t1[1], t1[2]) {
            return true;
        }
        if s1[edge] * s1[next] < 0 && same_strict_signs(t1[edge], t1[next], t2[0], t2[1], t2[2]) {
            return true;
        }
    }
    // A vertex lying strictly inside the other triangle (contact through
    // the interior, not at a corner or edge) also counts.
    for i in 0..3 {
        if s2[i] == 0 && strictly_inside(t2[i], t1) {
            return true;
        }
        if s1[i] == 0 && strictly_inside(t1[i], t2) {
            return true;
        }
    }
    false
}

fn same_strict_signs(p: Point, q: Point, a: Point, b: Point, c: Point) -> bool {
    let signs = [
        orient3d_sign(p, q, a, b),
        orient3d_sign(p, q, b, c),
        orient3d_sign(p, q, c, a),
    ];
    signs.iter().all(|&s| s > 0) || signs.iter().all(|&s| s < 0)
}

fn strictly_inside(point: Point, tri: [Point; 3]) -> bool {
    let (u, v) = projection_axes(tri);
    let signs = [
        orient2d_sign(tri[0], tri[1], point, u, v),
        orient2d_sign(tri[1], tri[2], point, u, v),
        orient2d_sign(tri[2], tri[0], point, u, v),
    ];
    signs.iter().all(|&s| s > 0) || signs.iter().all(|&s| s < 0)
}

fn coplanar_overlap(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let (u, v) = projection_axes(t1);
    for p in t2 {
        if strictly_inside(p, t1) {
            return true;
        }
    }
    for p in t1 {
        if strictly_inside(p, t2) {
            return true;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (a, b) = (t1[i], t1[(i + 1) % 3]);
            let (c, d) = (t2[j], t2[(j + 1) % 3]);
            if orient2d_sign(a, b, c, u, v) * orient2d_sign(a, b, d, u, v) < 0
                && orient2d_sign(c, d, a, u, v) * orient2d_sign(c, d, b, u, v) < 0
            {
                return true;
            }
        }
    }
    false
}

pub(super) fn projection_axes(tri: [Point; 3]) -> (usize, usize) {
    [(0, 1), (1, 2), (0, 2)]
        .into_iter()
        .find(|&(u, v)| orient2d_sign(tri[0], tri[1], tri[2], u, v) != 0)
        .unwrap_or((0, 1))
}

/// Sign of orient3d(a, b, c, d): determinant of (b-a, c-a, d-a).
pub(super) fn orient3d_sign(a: Point, b: Point, c: Point, d: Point) -> i32 {
    // A repeated point makes the determinant exactly zero even if the
    // integer fallback overflows and the floating evaluation leaves a residue.
    if d == a || d == b || d == c {
        return 0;
    }
    let rows = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let (u, v, w) = (rows(b, a), rows(c, a), rows(d, a));
    // Equal coordinate values subtract to exact zero, so a zero column
    // proves a zero determinant without any rounding.
    if (0..3).any(|k| u[k] == 0.0 && v[k] == 0.0 && w[k] == 0.0) {
        return 0;
    }
    let value = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    let perm = u[0].abs() * v[1].abs() * w[2].abs()
        + u[0].abs() * v[2].abs() * w[1].abs()
        + u[1].abs() * v[0].abs() * w[2].abs()
        + u[1].abs() * v[2].abs() * w[0].abs()
        + u[2].abs() * v[0].abs() * w[1].abs()
        + u[2].abs() * v[1].abs() * w[0].abs();
    // Rounded f64 differences and determinant terms have error bounded by
    // (7 + 56u) * u * permanent with u = 2^-53 (Shewchuk o3derrboundA),
    // which is below 8 * EPSILON * perm.
    if value.abs() > perm * f64::EPSILON * 8.0 {
        return sign_of(value);
    }
    exact::exact_orient3d_f64(a, b, c, d)
}

/// Sign of orient2d(a, b, p) on axes (u, v).
pub(super) fn orient2d_sign(a: Point, b: Point, p: Point, u: usize, v: usize) -> i32 {
    let (bua, bva) = (b[u] - a[u], b[v] - a[v]);
    let (pua, pva) = (p[u] - a[u], p[v] - a[v]);
    if (bua == 0.0 && pua == 0.0) || (bva == 0.0 && pva == 0.0) {
        return 0;
    }
    let value = bua * pva - bva * pua;
    let perm = bua.abs() * pva.abs() + bva.abs() * pua.abs();
    // The orient2d error bound (3 + 16u) * u * permanent with u = 2^-53
    // is below 4 * EPSILON * perm.
    if value.abs() > perm * f64::EPSILON * 4.0 {
        return sign_of(value);
    }
    exact::exact_orient2d_f64([a[u], a[v]], [b[u], b[v]], [p[u], p[v]])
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
