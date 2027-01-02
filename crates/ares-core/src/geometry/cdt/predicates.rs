//! Filtered orientation and incircle predicates with exact integer fallback
//! (`Triangulation_2.h` / `Constrained_Delaunay_triangulation_2.h`).

use super::exact::{exact_incircle_f64, exact_orient2d_f64};

/// Filtered orientation sign of projected points: the f64 determinant when
/// its permanent error bound proves it, otherwise the exact determinant.
pub(crate) fn orient_sign(points: &[[f64; 2]], a: usize, b: usize, c: usize) -> i32 {
    let (pa, pb, pc) = (points[a], points[b], points[c]);
    let (ux, uy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let (vx, vy) = (pc[0] - pa[0], pc[1] - pa[1]);
    let det = ux * vy - uy * vx;
    let bound = 1e-12 * (ux.abs() * vy.abs() + uy.abs() * vx.abs() + det.abs());
    certified(det, bound).unwrap_or_else(|| exact_orient2d_f64(pa, pb, pc))
}

/// Filtered incircle sign for point `d` against triangle `a, b, c` in
/// projected coordinates (positive = inside when the triangle is CCW).
pub(crate) fn incircle_sign(points: &[[f64; 2]], a: usize, b: usize, c: usize, d: usize) -> i32 {
    let rel = |index: usize| {
        [
            points[index][0] - points[d][0],
            points[index][1] - points[d][1],
        ]
    };
    let (pa, pb, pc) = (rel(a), rel(b), rel(c));
    let lift = |p: [f64; 2]| p[0] * p[0] + p[1] * p[1];
    let terms = [
        lift(pa) * (pb[0] * pc[1] - pc[0] * pb[1]),
        lift(pb) * (pc[0] * pa[1] - pa[0] * pc[1]),
        lift(pc) * (pa[0] * pb[1] - pb[0] * pa[1]),
    ];
    let det = terms[0] + terms[1] + terms[2];
    let permanent = |p: [f64; 2], q: [f64; 2]| (p[0] * q[1]).abs() + (p[1] * q[0]).abs();
    let bound = 1e-12
        * (lift(pa) * permanent(pb, pc)
            + lift(pb) * permanent(pc, pa)
            + lift(pc) * permanent(pa, pb));
    certified(det, bound)
        .unwrap_or_else(|| exact_incircle_f64(points[a], points[b], points[c], points[d]))
}

fn certified(det: f64, bound: f64) -> Option<i32> {
    if det > bound {
        Some(1)
    } else if det < -bound {
        Some(-1)
    } else {
        None
    }
}
