//! Exact `Compare_squared_distance_3` for a point and a segment: sign of
//! `squared_distance(p, [a, b]) - d2` over f64 inputs.
use super::super::minus;
use super::exact::{Big, common_nonzero_exponent, scaled_big, scaled_point};

type Point = [f64; 3];

fn dot(u: &[Big; 3], v: &[Big; 3]) -> Big {
    u[0].mul(&v[0]).add(&u[1].mul(&v[1])).add(&u[2].mul(&v[2]))
}

pub(crate) fn exact_compare_squared_distance_segment_f64(
    p: Point,
    a: Point,
    b: Point,
    d2: f64,
) -> i32 {
    let common =
        common_nonzero_exponent(&[p[0], p[1], p[2], a[0], a[1], a[2], b[0], b[1], b[2], d2]).min(0);
    let sp = scaled_point(p, common);
    let sa = scaled_point(a, common);
    let sb = scaled_point(b, common);
    let diff = [sp[0].sub(&sa[0]), sp[1].sub(&sa[1]), sp[2].sub(&sa[2])];
    let seg = [sb[0].sub(&sa[0]), sb[1].sub(&sa[1]), sb[2].sub(&sa[2])];
    let target = scaled_big(d2, 2 * common);
    let d = dot(&diff, &seg);
    if d.signum() <= 0 {
        return dot(&diff, &diff).sub(&target).signum();
    }
    let e = dot(&seg, &seg);
    if d.sub(&e).signum() > 0 {
        let diff_t = [sp[0].sub(&sb[0]), sp[1].sub(&sb[1]), sp[2].sub(&sb[2])];
        return dot(&diff_t, &diff_t).sub(&target).signum();
    }
    let cross = [
        seg[1].mul(&diff[2]).sub(&seg[2].mul(&diff[1])),
        seg[2].mul(&diff[0]).sub(&seg[0].mul(&diff[2])),
        seg[0].mul(&diff[1]).sub(&seg[1].mul(&diff[0])),
    ];
    dot(&cross, &cross).sub(&target.mul(&e)).signum()
}

/// Exact `collinear_3` over f64 points (CGAL `is_degenerate_triangle_face`).
pub(crate) fn exact_collinear_f64(p: Point, q: Point, r: Point) -> bool {
    let (u, v) = (minus(q, p), minus(r, p));
    let certain = |i: usize, j: usize| {
        let (a, b) = (u[i] * v[j], u[j] * v[i]);
        (a - b).abs() > 1e-12 * (a.abs() + b.abs())
    };
    if certain(0, 1) || certain(1, 2) || certain(2, 0) {
        return false;
    }
    let common =
        common_nonzero_exponent(&[p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]]).min(0);
    let sp = scaled_point(p, common);
    let sq = scaled_point(q, common);
    let sr = scaled_point(r, common);
    let u = [sq[0].sub(&sp[0]), sq[1].sub(&sp[1]), sq[2].sub(&sp[2])];
    let v = [sr[0].sub(&sp[0]), sr[1].sub(&sp[1]), sr[2].sub(&sp[2])];
    let c0 = u[1].mul(&v[2]).sub(&u[2].mul(&v[1]));
    let c1 = u[2].mul(&v[0]).sub(&u[0].mul(&v[2]));
    let c2 = u[0].mul(&v[1]).sub(&u[1].mul(&v[0]));
    c0.signum() == 0 && c1.signum() == 0 && c2.signum() == 0
}

/// Exact `Compare_distance_3`: sign of `|q - p| - |r - p|`.
pub(crate) fn exact_compare_distance(p: Point, q: Point, r: Point) -> i32 {
    let common =
        common_nonzero_exponent(&[p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]]).min(0);
    let sp = scaled_point(p, common);
    let squared = |other| {
        let point = scaled_point(other, common);
        let d = [0, 1, 2].map(|k| point[k].sub(&sp[k]));
        dot(&d, &d)
    };
    squared(q).sub(&squared(r)).signum()
}
