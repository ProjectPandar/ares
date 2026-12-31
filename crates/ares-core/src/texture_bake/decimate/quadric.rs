//! Quadric error metric helpers (`TextureBakeDecimate.cpp:25-125`).

use super::super::math::{Vec3d, cross_d, norm_d, sub_d};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Quadric {
    q: [f64; 10],
}

impl Quadric {
    pub(super) fn add_plane(&mut self, a: f64, b: f64, c: f64, d: f64) {
        self.q[0] += a * a;
        self.q[1] += a * b;
        self.q[2] += a * c;
        self.q[3] += a * d;
        self.q[4] += b * b;
        self.q[5] += b * c;
        self.q[6] += b * d;
        self.q[7] += c * c;
        self.q[8] += c * d;
        self.q[9] += d * d;
    }

    pub(super) fn add_assign(&mut self, o: &Quadric) {
        for (slot, other) in self.q.iter_mut().zip(o.q) {
            *slot += other;
        }
    }

    pub(super) fn eval(&self, x: f64, y: f64, z: f64) -> f64 {
        let q = &self.q;
        let t0 = q[0] * x * x;
        let t1 = 2.0 * q[1] * x * y;
        let t2 = 2.0 * q[2] * x * z;
        let t3 = 2.0 * q[3] * x;
        let t4 = q[4] * y * y;
        let t5 = 2.0 * q[5] * y * z;
        let t6 = 2.0 * q[6] * y;
        let t7 = q[7] * z * z;
        let t8 = 2.0 * q[8] * z;
        let t9 = q[9];
        ((((((((t0 + t1) + t2) + t3) + t4) + t5) + t6) + t7) + t8) + t9
    }
}

pub(super) fn eval_sum(qs: &[Quadric], v1: i32, v2: i32, p: Vec3d) -> f64 {
    qs[v1 as usize].eval(p[0], p[1], p[2]) + qs[v2 as usize].eval(p[0], p[1], p[2])
}

pub(super) fn solve_q(qs: &[Quadric], v1: i32, v2: i32, out: &mut Vec3d) -> bool {
    let a = &qs[v1 as usize].q;
    let b = &qs[v2 as usize].q;
    let a00 = a[0] + b[0];
    let a01 = a[1] + b[1];
    let a02 = a[2] + b[2];
    let a11 = a[4] + b[4];
    let a12 = a[5] + b[5];
    let a22 = a[7] + b[7];
    let b0 = -(a[3] + b[3]);
    let b1 = -(a[6] + b[6]);
    let b2 = -(a[8] + b[8]);

    let det = a00 * (a11 * a22 - a12 * a12) - a01 * (a01 * a22 - a12 * a02)
        + a02 * (a01 * a12 - a11 * a02);
    let max_el = a00
        .abs()
        .max(a01.abs())
        .max(a02.abs())
        .max(a11.abs())
        .max(a12.abs())
        .max(a22.abs());
    let threshold = max_el * max_el * max_el * 1e-10;
    if det.abs() < threshold.max(1e-30) {
        return false;
    }
    let inv = 1.0 / det;
    out[0] = inv
        * (b0 * (a11 * a22 - a12 * a12) - a01 * (b1 * a22 - a12 * b2)
            + a02 * (b1 * a12 - a11 * b2));
    out[1] = inv
        * (a00 * (b1 * a22 - a12 * b2) - b0 * (a01 * a22 - a12 * a02)
            + a02 * (a01 * b2 - b1 * a02));
    out[2] = inv
        * (a00 * (a11 * b2 - b1 * a12) - a01 * (a01 * b2 - b1 * a02)
            + b0 * (a01 * a12 - a11 * a02));
    true
}

pub(super) fn face_normal_unit(pos: &[Vec3d], a: i32, b: i32, c: i32) -> Vec3d {
    let n = cross_d(
        sub_d(pos[b as usize], pos[a as usize]),
        sub_d(pos[c as usize], pos[a as usize]),
    );
    let len = norm_d(n);
    if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0; 3]
    }
}
