//! Predicates of the triangulation: plane points, or space points seen
//! along a normal (`Projection_traits_base_3.h`).

use std::cmp::Ordering;

use super::super::self_intersection::exact::{
    exact_dot_dir_f64, exact_incircle_dir_f64, exact_incircle_f64, exact_orient2d_f64,
    exact_orient3d_dir_f64,
};
use super::super::{cross, dot, minus};

pub(in super::super) trait Plane {
    fn len(&self) -> usize;
    /// Positive if `a, b, c` turn left.
    fn orient(&self, a: usize, b: usize, c: usize) -> i32;
    /// Positive if `d` lies in the circle of the left turn `a, b, c`.
    fn incircle(&self, a: usize, b: usize, c: usize, d: usize) -> i32;
    fn compare_xy(&self, a: usize, b: usize) -> Ordering;
    /// Whether `b` lies strictly between `a` and `c` on their line.
    fn between(&self, a: usize, b: usize, c: usize) -> bool;
}

impl Plane for [[f64; 2]] {
    fn len(&self) -> usize {
        <[_]>::len(self)
    }

    fn orient(&self, a: usize, b: usize, c: usize) -> i32 {
        let (pa, pb, pc) = (self[a], self[b], self[c]);
        let (ux, uy) = (pb[0] - pa[0], pb[1] - pa[1]);
        let (vx, vy) = (pc[0] - pa[0], pc[1] - pa[1]);
        let det = ux * vy - uy * vx;
        let bound = 1e-12 * (ux.abs() * vy.abs() + uy.abs() * vx.abs() + det.abs());
        certified(det, bound).unwrap_or_else(|| exact_orient2d_f64(pa, pb, pc))
    }

    fn incircle(&self, a: usize, b: usize, c: usize, d: usize) -> i32 {
        let rel = |i: usize| [self[i][0] - self[d][0], self[i][1] - self[d][1]];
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
            .unwrap_or_else(|| exact_incircle_f64(self[a], self[b], self[c], self[d]))
    }

    fn compare_xy(&self, a: usize, b: usize) -> Ordering {
        self[a].partial_cmp(&self[b]).expect("finite point")
    }

    fn between(&self, a: usize, b: usize, c: usize) -> bool {
        let order = self.compare_xy(a, b);
        order.is_ne() && order == self.compare_xy(b, c)
    }
}

pub(in super::super) struct Projected<'a> {
    points: &'a [[f64; 3]],
    normal: [f64; 3],
    base1: [f64; 3],
    base2: [f64; 3],
}

impl<'a> Projected<'a> {
    pub(in super::super) fn new(points: &'a [[f64; 3]], normal: [f64; 3]) -> Self {
        let [x, y, z] = normal;
        let base1 = if z.abs() >= y.abs() {
            [z, 0.0, -x]
        } else {
            [y, -x, 0.0]
        };
        Self {
            points,
            normal,
            base1,
            base2: cross(normal, base1),
        }
    }
}

fn permanent(u: [f64; 3], v: [f64; 3], w: [f64; 3]) -> f64 {
    let [u, v, w] = [u, v, w].map(|p| p.map(f64::abs));
    u[0] * (v[1] * w[2] + v[2] * w[1])
        + u[1] * (v[0] * w[2] + v[2] * w[0])
        + u[2] * (v[0] * w[1] + v[1] * w[0])
}

impl Plane for Projected<'_> {
    fn len(&self) -> usize {
        self.points.len()
    }

    fn orient(&self, a: usize, b: usize, c: usize) -> i32 {
        let [p, q, r] = [a, b, c].map(|i| self.points[i]);
        let (u, v) = (minus(q, p), minus(r, p));
        let det = dot(cross(u, v), self.normal);
        certified(det, 1e-12 * permanent(u, v, self.normal))
            .unwrap_or_else(|| exact_orient3d_dir_f64(p, q, r, self.normal))
    }

    fn incircle(&self, a: usize, b: usize, c: usize, d: usize) -> i32 {
        let points = [a, b, c, d].map(|i| self.points[i]);
        let n = self.normal;
        let [p, q, r] = [0, 1, 2].map(|i| minus(points[i], points[3]));
        let lift = |v: [f64; 3]| dot(v, v) * dot(n, n) - dot(v, n).powi(2);
        let det = lift(p) * dot(cross(q, r), n)
            + lift(q) * dot(cross(r, p), n)
            + lift(r) * dot(cross(p, q), n);
        let size = |v: [f64; 3]| dot(v, v) * dot(n, n);
        let bound = size(p) * permanent(q, r, n)
            + size(q) * permanent(r, p, n)
            + size(r) * permanent(p, q, n);
        certified(det, 1e-12 * bound).unwrap_or_else(|| exact_incircle_dir_f64(points, n))
    }

    /// CGAL leaves this comparison unfiltered (`Filtered_projection_traits_3.h`),
    /// so the rounded value orders the points of a circle.
    fn compare_xy(&self, a: usize, b: usize) -> Ordering {
        let d = minus(self.points[a], self.points[b]);
        let sign = |base| dot(base, d).partial_cmp(&0.0).expect("finite point");
        sign(self.base1).then_with(|| sign(self.base2))
    }

    fn between(&self, a: usize, b: usize, c: usize) -> bool {
        let along =
            |base, i: usize, j: usize| exact_dot_dir_f64(self.points[i], self.points[j], base);
        let base = if along(self.base1, a, c) == 0 {
            self.base2
        } else {
            self.base1
        };
        along(base, a, b) * along(base, b, c) > 0
    }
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
