//! Exact dyadic big integers used by the 3D Delaunay predicates.

#[derive(Clone)]
pub(super) struct Big {
    neg: bool,
    mag: Vec<u32>,
}

impl Big {
    pub(super) fn zero() -> Self {
        Self {
            neg: false,
            mag: Vec::new(),
        }
    }

    fn from_mantissa(mantissa: u64, neg: bool) -> Self {
        let mut mag = vec![mantissa as u32, (mantissa >> 32) as u32];
        while mag.last() == Some(&0) {
            mag.pop();
        }
        Self {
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

    pub(super) fn shl_bits(&self, bits: u32) -> Self {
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
        Self { neg: self.neg, mag }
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
            Self {
                neg: self.neg,
                mag: Self::add_mag(&self.mag, &other.mag),
            }
            .normalized()
        } else if Self::cmp_mag(&self.mag, &other.mag) == std::cmp::Ordering::Less {
            Self {
                neg: other.neg,
                mag: Self::sub_mag(&other.mag, &self.mag),
            }
            .normalized()
        } else {
            Self {
                neg: self.neg,
                mag: Self::sub_mag(&self.mag, &other.mag),
            }
            .normalized()
        }
    }

    pub(super) fn sub(&self, other: &Self) -> Self {
        self.add(&Self {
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
        Self {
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

pub(super) fn common_exponent(values: &[f64]) -> i32 {
    values
        .iter()
        .copied()
        .filter(|&value| value != 0.0)
        .map(|value| decompose_f64(value).2)
        .min()
        .unwrap_or(0)
}

/// Exact `value * 2^-common` as a big integer.
pub(super) fn scaled(value: f64, common: i32) -> Big {
    let (neg, mantissa, exp) = decompose_f64(value);
    Big::from_mantissa(mantissa, neg).shl_bits((exp - common) as u32)
}

pub(super) fn difference(a: f64, b: f64, common: i32) -> Big {
    scaled(a, common).sub(&scaled(b, common))
}

fn det3(a: [&Big; 3], b: [&Big; 3], c: [&Big; 3]) -> Big {
    let t1 = b[1].mul(c[2]).sub(&b[2].mul(c[1]));
    let t2 = b[0].mul(c[2]).sub(&b[2].mul(c[0]));
    let t3 = b[0].mul(c[1]).sub(&b[1].mul(c[0]));
    a[0].mul(&t1).sub(&a[1].mul(&t2)).add(&a[2].mul(&t3))
}

pub(super) fn det4(rows: [[&Big; 4]; 4]) -> i32 {
    let cofactor = |c: usize| -> Big {
        let cols: Vec<usize> = (0..4).filter(|&j| j != c).collect();
        let r = [
            [rows[1][cols[0]], rows[1][cols[1]], rows[1][cols[2]]],
            [rows[2][cols[0]], rows[2][cols[1]], rows[2][cols[2]]],
            [rows[3][cols[0]], rows[3][cols[1]], rows[3][cols[2]]],
        ];
        let d = det3(r[0], r[1], r[2]);
        if c.is_multiple_of(2) {
            d
        } else {
            Big::zero().sub(&d)
        }
    };
    let mut sum = rows[0][0].mul(&cofactor(0));
    for (c, cell) in rows[0].iter().enumerate().skip(1) {
        sum = sum.add(&(*cell).mul(&cofactor(c)));
    }
    sum.signum()
}
