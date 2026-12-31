use super::ops::{get_orthogonal, orthonormal_basis};
use super::polynomial::{Polynomial1, roots_find};
use super::types::{DistAndPoints, MeasurementResult, Vec3};

#[derive(Clone, Copy)]
struct ClosestInfo {
    sqr_distance: f64,
    circle0_closest: Vec3,
    circle1_closest: Vec3,
}

impl Default for ClosestInfo {
    fn default() -> Self {
        Self {
            sqr_distance: 0.0,
            circle0_closest: Vec3::ZERO,
            circle1_closest: Vec3::ZERO,
        }
    }
}

pub fn circle_circle(
    (c0, r0, n0): (Vec3, f64, Vec3),
    (c1, r1, n1): (Vec3, f64, Vec3),
    deal_circle_result: bool,
) -> MeasurementResult {
    let mut result = MeasurementResult::default();
    let mut candidates = [ClosestInfo::default(); 16];
    let d = c1.minus(c0);
    if !super::types::are_parallel_vec(n0, n1) {
        let one = 1.0;
        let two = 2.0;
        let zero = 0.0;
        let r0sqr = r0 * r0;
        let r1sqr = r1 * r1;
        let basis = orthonormal_basis(n1);
        let u1 = basis[0];
        let v1 = basis[1];
        let n0xd = n0.cross(d);
        let n0xu1 = n0.cross(u1);
        let n0xv1 = n0.cross(v1);
        let a0 = r1 * d.dot(u1);
        let a1 = r1 * d.dot(v1);
        let a2 = n0xd.dot(n0xd);
        let a3 = r1 * n0xd.dot(n0xu1);
        let a4 = r1 * n0xd.dot(n0xv1);
        let a5 = r1sqr * n0xu1.dot(n0xu1);
        let a6 = r1sqr * n0xu1.dot(n0xv1);
        let a7 = r1sqr * n0xv1.dot(n0xv1);
        let p0 = Polynomial1::from_values(&[a2 + a7, two * a3, a5 - a7]);
        let p1 = Polynomial1::from_values(&[two * a4, two * a6]);
        let p2 = Polynomial1::from_values(&[zero, a1]);
        let p3 = Polynomial1::from_values(&[-a0]);
        let p4 = Polynomial1::from_values(&[-a6, a4, two * a6]);
        let p5 = Polynomial1::from_values(&[-a3, a7 - a5]);
        let tmp0 = Polynomial1::from_values(&[one, zero, -one]);
        let tmp1 = p2.mul(&p2).add(&tmp0.mul(&p3).mul(&p3));
        let tmp2 = p2.mul(&p3).scale(two);
        let tmp3 = p4.mul(&p4).add(&tmp0.mul(&p5).mul(&p5));
        let tmp4 = p4.mul(&p5).scale(two);
        let p6 = p0
            .mul(&tmp1)
            .add(&tmp0.mul(&p1).mul(&tmp2))
            .sub(&tmp3.scale(r0sqr));
        let p7 = p0.mul(&tmp2).add(&p1.mul(&tmp1)).sub(&tmp4.scale(r0sqr));
        let max_iterations = 128_u32;
        let pairs = if p7.degree() > 0 || p7.c[0] != zero {
            let phi = p6.mul(&p6).sub(&tmp0.mul(&p7).mul(&p7));
            let roots = roots_find(phi.degree() as i32, &phi.c, max_iterations);
            root_pairs(&p6, &p7, roots, true)
        } else {
            let roots = roots_find(p6.degree() as i32, &p6.c, max_iterations);
            root_pairs(&p6, &p7, roots, false)
        };
        for (i, &(cs, sn)) in pairs.iter().enumerate() {
            let info = &mut candidates[i];
            let delta = d.plus(u1.scale(cs).plus(v1.scale(sn)).scale(r1));
            info.circle1_closest = c0.plus(delta);
            let n0_d_delta = n0.dot(delta);
            let len_n0x_delta = n0.cross(delta).norm();
            if len_n0x_delta > 0.0 {
                let diff = len_n0x_delta - r0;
                info.sqr_distance = n0_d_delta * n0_d_delta + diff * diff;
                let mut delta = delta.minus(n0.scale(n0_d_delta));
                delta = delta.normalized();
                info.circle0_closest = c0.plus(delta.scale(r0));
            } else {
                let r0u0 = get_orthogonal(n0, true).scale(r0);
                let diff = delta.minus(r0u0);
                info.sqr_distance = diff.dot(diff);
                info.circle0_closest = c0.plus(r0u0);
            }
        }
        candidates[..pairs.len()]
            .sort_by(|a, b| a.sqr_distance.partial_cmp(&b.sqr_distance).unwrap());
    } else {
        let info = &mut candidates[0];
        let n0_dd = n0.dot(d);
        let norm_proj = n0.scale(n0_dd);
        let comp_proj = d.minus(norm_proj);
        let mut u = comp_proj;
        let d_norm = u.norm();
        u = u.normalized();
        let dmr1 = d_norm - r1;
        let distance;
        if dmr1 >= r0 {
            distance = dmr1 - r0;
            info.circle0_closest = c0.plus(u.scale(r0));
            info.circle1_closest = c1.minus(u.scale(r1));
        } else {
            let dpr1 = d_norm + r1;
            if dpr1 <= r0 {
                distance = r0 - dpr1;
                set_parallel_closest(info, (c0, r0), (c1, r1), (n0, u, d_norm), false);
            } else if dmr1 <= -r0 {
                distance = -r0 - dmr1;
                set_parallel_closest(info, (c0, r0), (c1, r1), (n0, u, d_norm), true);
            } else {
                distance = c1.minus(c0).norm();
                info.circle0_closest = c0;
                info.circle1_closest = c1;
            }
        }
        info.sqr_distance = distance * distance;
    }
    if !deal_circle_result {
        let c = candidates[0];
        result.distance_infinite = Some(DistAndPoints::new(
            c.sqr_distance.sqrt(),
            c.circle0_closest,
            c.circle1_closest,
        ));
    } else {
        result.distance_strict = Some(DistAndPoints::new(c0.minus(c1).norm(), c0, c1));
    }
    result
}

fn root_pairs(
    p6: &Polynomial1,
    p7: &Polynomial1,
    roots: Vec<f64>,
    has_p7: bool,
) -> Vec<(f64, f64)> {
    let mut sorted = roots;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sorted.dedup();
    let mut pairs = Vec::with_capacity(16);
    for cs in sorted {
        if cs.abs() > 1.0 {
            continue;
        }
        if !has_p7 {
            push_symmetric_pairs(&mut pairs, cs);
            continue;
        }
        let temp = p7.eval(cs);
        if temp != 0.0 {
            pairs.push((cs, -p6.eval(cs) / temp));
        } else {
            push_symmetric_pairs(&mut pairs, cs);
        }
    }
    pairs
}

fn push_symmetric_pairs(pairs: &mut Vec<(f64, f64)>, cs: f64) {
    let temp = (1.0 - cs * cs).max(0.0);
    let sn = temp.sqrt();
    pairs.push((cs, sn));
    if sn != 0.0 {
        pairs.push((cs, -sn));
    }
}

fn set_parallel_closest(
    info: &mut ClosestInfo,
    (c0, r0): (Vec3, f64),
    (c1, r1): (Vec3, f64),
    (n0, u, d_norm): (Vec3, Vec3, f64),
    opposite: bool,
) {
    if d_norm > 0.0 {
        if opposite {
            info.circle0_closest = c0.minus(u.scale(r0));
            info.circle1_closest = c1.minus(u.scale(r1));
        } else {
            info.circle0_closest = c0.plus(u.scale(r0));
            info.circle1_closest = c1.plus(u.scale(r1));
        }
        return;
    }
    let u = get_orthogonal(n0, true);
    info.circle0_closest = c0.plus(u.scale(r0));
    info.circle1_closest = c1.plus(u.scale(r1));
}
