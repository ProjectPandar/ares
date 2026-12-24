//! Exact triangle-triangle predicates for closed shells.
//!
//! CGAL `PMP::self_intersections` (`MeshRepair.cpp:850-874`) decides pairs
//! with the EPICK kernel: exact orientation predicates. `properly_intersect`
//! remains the strict crossing predicate used for shell classification;
//! `count::intersecting_faces` follows CGAL's `do_faces_intersect`,
//! including shared-edge/vertex and boundary contacts, over an AABB tree.

pub(super) mod exact;

type Point = [f32; 3];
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
    let (u, v) = axes(dominant_axis(tri));
    let signs = [
        orient2d_sign(tri[0], tri[1], point, u, v),
        orient2d_sign(tri[1], tri[2], point, u, v),
        orient2d_sign(tri[2], tri[0], point, u, v),
    ];
    signs.iter().all(|&s| s > 0) || signs.iter().all(|&s| s < 0)
}

fn coplanar_overlap(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let (u, v) = axes(dominant_axis(t1));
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

pub(super) fn dominant_axis(tri: [Point; 3]) -> usize {
    let [a, b, c] = tri;
    let sub = |p: Point, q: Point| {
        [
            f64::from(p[0] - q[0]),
            f64::from(p[1] - q[1]),
            f64::from(p[2] - q[2]),
        ]
    };
    let (e1, e2) = (sub(b, a), sub(c, a));
    let n = [
        (e1[1] * e2[2] - e1[2] * e2[1]).abs(),
        (e1[2] * e2[0] - e1[0] * e2[2]).abs(),
        (e1[0] * e2[1] - e1[1] * e2[0]).abs(),
    ];
    if n[0] >= n[1] && n[0] >= n[2] {
        0
    } else if n[1] >= n[2] {
        1
    } else {
        2
    }
}

pub(super) fn axes(dropped: usize) -> (usize, usize) {
    match dropped {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

/// Sign of orient3d(a, b, c, d): determinant of (b-a, c-a, d-a).
pub(super) fn orient3d_sign(a: Point, b: Point, c: Point, d: Point) -> i32 {
    // A repeated point makes the determinant exactly zero even if the
    // integer fallback overflows and the floating evaluation leaves a residue.
    if d == a || d == b || d == c {
        return 0;
    }
    let f = |p: Point| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
    let (fa, fb, fc, fd) = (f(a), f(b), f(c), f(d));
    let rows = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let (u, v, w) = (rows(fb, fa), rows(fc, fa), rows(fd, fa));
    let value = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    let perm = u[0].abs() * v[1].abs() * w[2].abs()
        + u[0].abs() * v[2].abs() * w[1].abs()
        + u[1].abs() * v[0].abs() * w[2].abs()
        + u[1].abs() * v[2].abs() * w[0].abs()
        + u[2].abs() * v[0].abs() * w[1].abs()
        + u[2].abs() * v[1].abs() * w[0].abs();
    if value.abs() > perm * f64::EPSILON * 65536.0 {
        return sign_of(value);
    }
    exact::exact_orient3d(a, b, c, d).unwrap_or_else(|| sign_of(value))
}

/// Sign of orient2d(a, b, p) on axes (u, v).
pub(super) fn orient2d_sign(a: Point, b: Point, p: Point, u: usize, v: usize) -> i32 {
    let (bua, bva) = (
        f64::from(b[u]) - f64::from(a[u]),
        f64::from(b[v]) - f64::from(a[v]),
    );
    let (pua, pva) = (
        f64::from(p[u]) - f64::from(a[u]),
        f64::from(p[v]) - f64::from(a[v]),
    );
    let value = bua * pva - bva * pua;
    let perm = bua.abs() * pva.abs() + bva.abs() * pua.abs();
    if value.abs() > perm * f64::EPSILON * 65536.0 {
        return sign_of(value);
    }
    exact::exact_orient2d([a[u], a[v]], [b[u], b[v]], [p[u], p[v]])
        .unwrap_or_else(|| sign_of(value))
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
