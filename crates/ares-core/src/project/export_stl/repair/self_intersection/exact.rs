//! Exact orientation and circle signs for f64 inputs.

/// Exact (mantissa, exponent) of an f64 with trailing mantissa zeroes
/// stripped: value = mantissa * 2^exponent.
fn decompose_fast(x: f64) -> (i128, i32) {
    if x == 0.0 {
        return (0, 0);
    }
    let bits = x.to_bits();
    let sign = if bits >> 63 == 1 { -1i128 } else { 1i128 };
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (mut mantissa, mut exponent) = if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1u64 << 52), exp - 1023 - 52)
    };
    let trailing = mantissa.trailing_zeros();
    mantissa >>= trailing;
    exponent += trailing as i32;
    (sign * i128::from(mantissa), exponent)
}

fn shl_fit(x: i128, bits: u32) -> Option<i128> {
    if x == 0 {
        return Some(0);
    }
    if bits >= 128 {
        return None;
    }
    let width = 128 - x.unsigned_abs().leading_zeros();
    if width + bits > 126 {
        return None;
    }
    Some(x << bits)
}

fn orient3d_i128(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Option<i32> {
    let diff = |p: [f64; 3], q: [f64; 3]| -> Option<[(i128, i32); 3]> {
        let mut out = [(0i128, 0i32); 3];
        for k in 0..3 {
            let (mp, ep) = decompose_fast(p[k]);
            let (mq, eq) = decompose_fast(q[k]);
            let e = ep.min(eq);
            out[k] = (
                shl_fit(mp, (ep - e) as u32)?.checked_sub(shl_fit(mq, (eq - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v, w) = (diff(b, a)?, diff(c, a)?, diff(d, a)?);
    let common = u
        .iter()
        .chain(v.iter())
        .chain(w.iter())
        .map(|&(_, e)| e)
        .min()?;
    let aligned = |rows: [(i128, i32); 3]| -> Option<[i128; 3]> {
        let mut out = [0i128; 3];
        for k in 0..3 {
            out[k] = shl_fit(rows[k].0, (rows[k].1 - common) as u32)?;
        }
        Some(out)
    };
    let (u, v, w) = (aligned(u)?, aligned(v)?, aligned(w)?);
    let term = |x: i128, y: i128, z: i128| x.checked_mul(y).and_then(|t| t.checked_mul(z));
    let det = term(u[0], v[1], w[2])?
        .checked_sub(term(u[0], v[2], w[1])?)?
        .checked_sub(term(u[1], v[0], w[2])?)?
        .checked_add(term(u[1], v[2], w[0])?)?
        .checked_add(term(u[2], v[0], w[1])?)?
        .checked_sub(term(u[2], v[1], w[0])?)?;
    Some(det.signum() as i32)
}

fn orient2d_i128(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> Option<i32> {
    let diff = |q: [f64; 2], r: [f64; 2]| -> Option<[(i128, i32); 2]> {
        let mut out = [(0i128, 0i32); 2];
        for k in 0..2 {
            let (mq, eq) = decompose_fast(q[k]);
            let (mr, er) = decompose_fast(r[k]);
            let e = eq.min(er);
            out[k] = (
                shl_fit(mq, (eq - e) as u32)?.checked_sub(shl_fit(mr, (er - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v) = (diff(b, a)?, diff(p, a)?);
    let common = u.iter().chain(v.iter()).map(|&(_, e)| e).min()?;
    let aligned = |rows: [(i128, i32); 2]| -> Option<[i128; 2]> {
        Some([
            shl_fit(rows[0].0, (rows[0].1 - common) as u32)?,
            shl_fit(rows[1].0, (rows[1].1 - common) as u32)?,
        ])
    };
    let (u, v) = (aligned(u)?, aligned(v)?);
    let det = u[0]
        .checked_mul(v[1])?
        .checked_sub(u[1].checked_mul(v[0])?)?;
    Some(det.signum() as i32)
}

/// Exact orientation sign over f64 points using i128 when it fits and
/// the big-integer fallback otherwise.
pub(crate) fn exact_orient3d_f64(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> i32 {
    orient3d_i128(a, b, c, d).unwrap_or_else(|| exact_orient3d_f64_big(a, b, c, d))
}

pub(crate) fn exact_orient2d_f64(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> i32 {
    orient2d_i128(a, b, c).unwrap_or_else(|| exact_orient2d_f64_big(a, b, c))
}

/// Sign-magnitude big integer for exact f64 predicate evaluation
/// (filtered-predicate fallback): little-endian `u32` limbs.
#[derive(Clone)]
pub(super) struct Big {
    neg: bool,
    mag: Vec<u32>,
}

impl Big {
    fn zero() -> Self {
        Big {
            neg: false,
            mag: Vec::new(),
        }
    }

    fn from_mantissa(mantissa: u64, neg: bool) -> Self {
        let mut mag = vec![mantissa as u32, (mantissa >> 32) as u32];
        while mag.last() == Some(&0) {
            mag.pop();
        }
        Big {
            neg: neg && !mag.is_empty(),
            mag,
        }
    }

    fn normalized(mut self) -> Self {
        while self.mag.last() == Some(&0) {
            self.mag.pop();
        }
        if self.mag.is_empty() {
            self.neg = false;
        }
        self
    }

    fn shl_bits(&self, bits: u32) -> Self {
        if self.mag.is_empty() || bits == 0 {
            return self.clone();
        }
        let limbs = (bits / 32) as usize;
        let shift = bits % 32;
        let mut mag = vec![0u32; limbs];
        if shift == 0 {
            mag.extend_from_slice(&self.mag);
        } else {
            let mut carry = 0u32;
            for &limb in &self.mag {
                mag.push((limb << shift) | carry);
                carry = limb >> (32 - shift);
            }
            if carry != 0 {
                mag.push(carry);
            }
        }
        Big { neg: self.neg, mag }
    }

    fn cmp_mag(a: &[u32], b: &[u32]) -> std::cmp::Ordering {
        if a.len() != b.len() {
            return a.len().cmp(&b.len());
        }
        for index in (0..a.len()).rev() {
            if a[index] != b[index] {
                return a[index].cmp(&b[index]);
            }
        }
        std::cmp::Ordering::Equal
    }

    fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
        let mut carry = 0u64;
        for index in 0..a.len().max(b.len()) {
            let sum = u64::from(*a.get(index).unwrap_or(&0))
                + u64::from(*b.get(index).unwrap_or(&0))
                + carry;
            out.push(sum as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        out
    }

    /// `a - b` on magnitudes, requiring `a >= b`.
    fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut out = Vec::with_capacity(a.len());
        let mut borrow = 0i64;
        for (index, &limb) in a.iter().enumerate() {
            let diff = i64::from(limb) - i64::from(*b.get(index).unwrap_or(&0)) - borrow;
            if diff < 0 {
                out.push((diff + (1i64 << 32)) as u32);
                borrow = 1;
            } else {
                out.push(diff as u32);
                borrow = 0;
            }
        }
        out
    }

    pub(super) fn add(&self, other: &Self) -> Self {
        if self.neg == other.neg {
            Big {
                neg: self.neg,
                mag: Self::add_mag(&self.mag, &other.mag),
            }
            .normalized()
        } else if Self::cmp_mag(&self.mag, &other.mag) == std::cmp::Ordering::Less {
            Big {
                neg: other.neg,
                mag: Self::sub_mag(&other.mag, &self.mag),
            }
            .normalized()
        } else {
            Big {
                neg: self.neg,
                mag: Self::sub_mag(&self.mag, &other.mag),
            }
            .normalized()
        }
    }

    pub(super) fn sub(&self, other: &Self) -> Self {
        self.add(&Big {
            neg: !other.neg,
            mag: other.mag.clone(),
        })
    }

    pub(super) fn mul(&self, other: &Self) -> Self {
        if self.mag.is_empty() || other.mag.is_empty() {
            return Self::zero();
        }
        let mut mag = vec![0u32; self.mag.len() + other.mag.len()];
        for (i, &a) in self.mag.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.mag.iter().enumerate() {
                let product = u64::from(a) * u64::from(b) + u64::from(mag[i + j]) + carry;
                mag[i + j] = product as u32;
                carry = product >> 32;
            }
            mag[i + other.mag.len()] = carry as u32;
        }
        Big {
            neg: self.neg != other.neg,
            mag,
        }
        .normalized()
    }

    pub(super) fn signum(&self) -> i32 {
        if self.mag.is_empty() {
            0
        } else if self.neg {
            -1
        } else {
            1
        }
    }
}

/// Exact `(negative, mantissa, exponent)` of an f64:
/// value = sign * mantissa * 2^exponent.
pub(super) fn decompose_f64(x: f64) -> (bool, u64, i32) {
    let bits = x.to_bits();
    let neg = bits >> 63 == 1;
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    if exp == 0 {
        (neg, frac, -1074)
    } else {
        (neg, frac | (1u64 << 52), exp - 1023 - 52)
    }
}

/// Aligned exact difference `a - b` scaled by `2^-common`.
fn aligned_diff(a: f64, b: f64, common: i32) -> Big {
    let term = |x: f64| {
        let (neg, mantissa, exp) = decompose_f64(x);
        Big::from_mantissa(mantissa, neg).shl_bits((exp - common) as u32)
    };
    term(a).sub(&term(b))
}

fn common_exponent(values: &[f64]) -> i32 {
    values
        .iter()
        .map(|&value| decompose_f64(value).2)
        .min()
        .unwrap_or(0)
}

/// Exact orientation sign over f64 points (the filtered
/// predicate's fallback): sign of `(b - a) x (c - a)`.
pub(crate) fn exact_orient2d_f64_big(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> i32 {
    let common = common_exponent(&[a[0], a[1], b[0], b[1], c[0], c[1]]);
    let ux = aligned_diff(b[0], a[0], common);
    let uy = aligned_diff(b[1], a[1], common);
    let vx = aligned_diff(c[0], a[0], common);
    let vy = aligned_diff(c[1], a[1], common);
    ux.mul(&vy).sub(&uy.mul(&vx)).signum()
}

/// Exact incircle sign over f64 points: positive when `d` lies
/// strictly inside the circumcircle of a counter-clockwise
/// triangle `a, b, c`.
pub(crate) fn exact_incircle_f64(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> i32 {
    let common = common_exponent(&[a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]]);
    let rel = |p: [f64; 2]| {
        [
            aligned_diff(p[0], d[0], common),
            aligned_diff(p[1], d[1], common),
        ]
    };
    let (pa, pb, pc) = (rel(a), rel(b), rel(c));
    let lift = |p: &[Big; 2]| p[0].mul(&p[0]).add(&p[1].mul(&p[1]));
    let det2 = |u: &Big, v: &Big, w: &Big, z: &Big| u.mul(z).sub(&v.mul(w));
    let det = lift(&pa)
        .mul(&det2(&pb[0], &pb[1], &pc[0], &pc[1]))
        .sub(&lift(&pb).mul(&det2(&pa[0], &pa[1], &pc[0], &pc[1])))
        .add(&lift(&pc).mul(&det2(&pa[0], &pa[1], &pb[0], &pb[1])));
    det.signum()
}

pub(super) fn common_nonzero_exponent(values: &[f64]) -> i32 {
    values
        .iter()
        .copied()
        .filter(|&value| value != 0.0)
        .map(|value| decompose_f64(value).2)
        .min()
        .unwrap_or(0)
}

pub(super) fn scaled_big(x: f64, common: i32) -> Big {
    let (neg, mantissa, exp) = decompose_f64(x);
    Big::from_mantissa(mantissa, neg).shl_bits((exp - common) as u32)
}

pub(super) fn scaled_point(p: [f64; 3], common: i32) -> [Big; 3] {
    std::array::from_fn(|k| scaled_big(p[k], common))
}

fn scaled_difference(p: [f64; 3], q: [f64; 3], common: i32) -> [Big; 3] {
    std::array::from_fn(|k| scaled_big(p[k], common).sub(&scaled_big(q[k], common)))
}

fn exact_det3(u: [Big; 3], v: [Big; 3], w: [Big; 3]) -> i32 {
    let det = u[0]
        .mul(&v[1].mul(&w[2]).sub(&v[2].mul(&w[1])))
        .sub(&u[1].mul(&v[0].mul(&w[2]).sub(&v[2].mul(&w[0]))))
        .add(&u[2].mul(&v[0].mul(&w[1]).sub(&v[1].mul(&w[0]))));
    det.signum()
}

fn common4(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> i32 {
    common_nonzero_exponent(&[
        a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2], d[0], d[1], d[2],
    ])
}

/// Exact orientation sign over f64 points: sign of
/// `det(b - a, c - a, d - a)`.
pub(crate) fn exact_orient3d_f64_big(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> i32 {
    let common = common4(a, b, c, d);
    exact_det3(
        scaled_difference(b, a, common),
        scaled_difference(c, a, common),
        scaled_difference(d, a, common),
    )
}

/// Exact orientation sign over f64 points and a direction vector:
/// sign of `det(b - a, c - a, direction)`.
pub(crate) fn exact_orient3d_dir_f64(
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    direction: [f64; 3],
) -> i32 {
    let common = common4(a, b, c, direction);
    exact_det3(
        scaled_difference(b, a, common),
        scaled_difference(c, a, common),
        scaled_point(direction, common),
    )
}
