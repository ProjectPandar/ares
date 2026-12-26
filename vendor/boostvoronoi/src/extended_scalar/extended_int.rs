// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_ctypes.hpp header file
//
//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)
//
// Ported from C++ boost 1.76.0 to Rust in 2020/2021 by Eadf (github.com/eadf)

//! Utilities for big integers. Supports next set of arithmetic operations: +, -, *.

use crate::cast;
use num_traits::{One, PrimInt as InputType, Zero};
use smallvec::SmallVec;
use std::cmp;

#[cfg(test)]
mod extendedint_tests;
mod ops;

/// Inline limb capacity in 64-bit words (`16 * 64 = 1024` bits, equivalent to
/// 32 upstream 32-bit limbs in `boost::polygon::detail::extended_int<N>`).
/// Fits 64-bit coordinate `eval4` intermediates inline without zeroing unused
/// stack space, while spilling cleanly to the heap beyond 1024 bits.
const INLINE_LIMBS: usize = 16;

/// Stack-allocated big integer class with heap spillover beyond 1024 bits.
/// Supports next set of arithmetic operations: +, -, *.
/// Ported from `voronoi_ctypes.hpp` (`boost::polygon::detail::extended_int<N>`).
#[derive(Clone)]
pub struct ExtendedInt {
    chunks_: SmallVec<[u64; INLINE_LIMBS]>,
    /// Signed limb count: `0` for zero, `+k` for positive `k` active `u64` limbs,
    /// `-k` for negative `k` active `u64` limbs.
    count_: i32,
}

impl<I: InputType> From<I> for ExtendedInt {
    #[inline]
    ///```
    /// # use boostvoronoi::extended_scalar::extended_int::ExtendedInt;
    ///
    /// let aa = 41231332_f64;
    /// let a = ExtendedInt::from(aa as i32);
    /// approx::assert_ulps_eq!(a.d(), aa);
    /// ```
    fn from(that: I) -> Self {
        let that = cast::<I, i64>(that);
        let mut rv = Self::zero();
        if that != 0 {
            rv.chunks_.push(that.unsigned_abs());
            rv.count_ = if that > 0 { 1 } else { -1 };
        }
        rv
    }
}

impl One for ExtendedInt {
    #[inline]
    fn one() -> Self {
        Self::from(1_i32)
    }
}

impl Zero for ExtendedInt {
    #[inline]
    fn zero() -> Self {
        Self {
            chunks_: SmallVec::new(),
            count_: 0,
        }
    }

    #[inline]
    fn is_zero(&self) -> bool {
        self.count_ == 0
    }
}

impl ExtendedInt {
    /// Return the mantissa and exponent components of this integer.
    /// `value` ≈ `mantissa` * 2^`exponent`, bit-identical to upstream 32-bit chunk `p()`.
    pub fn p(&self) -> (f64, i32) {
        const SEP: f64 = 0x1_0000_0000_u64 as f64;
        let s = self.chunks_.as_slice();
        let n = s.len();
        if n == 0 {
            return (0.0, 0);
        }
        let top = s[n - 1];
        let top_hi = (top >> 32) as u32;
        let top_lo = top as u32;
        let (mut mant, exp) = if n == 1 {
            if top_hi == 0 {
                (top_lo as f64, 0)
            } else {
                ((top_hi as f64) * SEP + (top_lo as f64), 0)
            }
        } else {
            let prev = s[n - 2];
            let prev_hi = (prev >> 32) as u32;
            let prev_lo = prev as u32;
            let (c0, c1, c2, len32) = if top_hi != 0 {
                (top_hi, top_lo, prev_hi, 2 * n)
            } else {
                (top_lo, prev_hi, prev_lo, 2 * n - 1)
            };
            let m = ((c0 as f64) * SEP + (c1 as f64)) * SEP + (c2 as f64);
            (m, ((len32 - 3) << 5) as i32)
        };
        if self.count_ < 0 {
            mant = -mant;
        }
        (mant, exp)
    }

    #[inline(always)]
    pub fn is_pos(&self) -> bool {
        self.count_ > 0
    }

    #[inline(always)]
    pub fn is_neg(&self) -> bool {
        self.count_ < 0
    }

    #[inline(always)]
    pub fn is_zero(&self) -> bool {
        self.count_ == 0
    }

    #[inline(always)]
    /// converts to f64
    pub fn d(&self) -> f64 {
        let p = self.p();
        libm::ldexp(p.0, p.1)
    }

    #[inline(always)]
    /// return the number of active 64-bit limbs
    pub fn size(&self) -> usize {
        self.chunks_.len()
    }

    /// this method assumes self is an empty object
    pub(super) fn add_others(&mut self, e1: &Self, e2: &Self) {
        if e1.count_ == 0 {
            self.chunks_.extend_from_slice(&e2.chunks_);
            self.count_ = e2.count_;
            return;
        }
        if e2.count_ == 0 {
            self.chunks_.extend_from_slice(&e1.chunks_);
            self.count_ = e1.count_;
            return;
        }
        if (e1.count_ > 0) ^ (e2.count_ > 0) {
            self.dif_slice(&e1.chunks_, &e2.chunks_);
        } else {
            self.add_slice(&e1.chunks_, &e2.chunks_);
        }
        if e1.count_ < 0 {
            self.count_ = -self.count_;
        }
    }

    /// this method assumes self is an empty object
    pub(super) fn dif_other(&mut self, e1: &Self, e2: &Self) {
        if e1.count_ == 0 {
            self.chunks_.extend_from_slice(&e2.chunks_);
            self.count_ = -e2.count_;
            return;
        }
        if e2.count_ == 0 {
            self.chunks_.extend_from_slice(&e1.chunks_);
            self.count_ = e1.count_;
            return;
        }
        if (e1.count_ > 0) ^ (e2.count_ > 0) {
            self.add_slice(&e1.chunks_, &e2.chunks_);
        } else {
            self.dif_slice(&e1.chunks_, &e2.chunks_);
        }
        if e1.count_ < 0 {
            self.count_ = -self.count_;
        }
    }

    fn add_slice(&mut self, c1: &[u64], c2: &[u64]) {
        let (big, small) = if c1.len() >= c2.len() {
            (c1, c2)
        } else {
            (c2, c1)
        };
        let sz1 = big.len();
        let sz2 = small.len();
        self.chunks_.reserve(sz1 + 1);
        let mut carry = 0_u64;
        for i in 0..sz2 {
            let (s1, ov1) = big[i].overflowing_add(small[i]);
            let (s2, ov2) = s1.overflowing_add(carry);
            self.chunks_.push(s2);
            carry = u64::from(ov1 || ov2);
        }
        for &limb in &big[sz2..sz1] {
            let (s, ov) = limb.overflowing_add(carry);
            self.chunks_.push(s);
            carry = u64::from(ov);
        }
        if carry != 0 {
            self.chunks_.push(carry);
        }
        self.count_ = self.chunks_.len() as i32;
    }

    fn dif_slice(&mut self, c1: &[u64], c2: &[u64]) {
        let (big, small, n, neg) = match c1.len().cmp(&c2.len()) {
            cmp::Ordering::Greater => (c1, c2, c1.len(), false),
            cmp::Ordering::Less => (c2, c1, c2.len(), true),
            cmp::Ordering::Equal => {
                let mut idx = c1.len();
                let mut ord = cmp::Ordering::Equal;
                while idx > 0 {
                    idx -= 1;
                    ord = c1[idx].cmp(&c2[idx]);
                    if ord != cmp::Ordering::Equal {
                        break;
                    }
                }
                match ord {
                    cmp::Ordering::Equal => {
                        self.count_ = 0;
                        return;
                    }
                    cmp::Ordering::Greater => (c1, c2, idx + 1, false),
                    cmp::Ordering::Less => (c2, c1, idx + 1, true),
                }
            }
        };
        let m = small.len().min(n);
        self.chunks_.reserve(n);
        let mut borrow = 0_u64;
        for i in 0..m {
            let (d1, b1) = big[i].overflowing_sub(small[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            self.chunks_.push(d2);
            borrow = u64::from(b1 || b2);
        }
        for &limb in &big[m..n] {
            let (d, b) = limb.overflowing_sub(borrow);
            self.chunks_.push(d);
            borrow = u64::from(b);
        }
        while self.chunks_.last() == Some(&0) {
            let _ = self.chunks_.pop();
        }
        let len = self.chunks_.len() as i32;
        self.count_ = if neg { -len } else { len };
    }

    pub(super) fn mul_other(&mut self, e1: &Self, e2: &Self) {
        if e1.count_ == 0 || e2.count_ == 0 {
            self.count_ = 0;
            return;
        }
        self.mul_slice(&e1.chunks_, &e2.chunks_);
        if (e1.count_ > 0) ^ (e2.count_ > 0) {
            self.count_ = -self.count_;
        }
    }

    pub(super) fn mul_u64(&mut self, e1: &Self, rhs: u64, rhs_neg: bool) {
        if e1.count_ == 0 || rhs == 0 {
            self.count_ = 0;
            return;
        }
        self.mul_slice_u64(&e1.chunks_, rhs);
        if (e1.count_ < 0) ^ rhs_neg {
            self.count_ = -self.count_;
        }
    }

    #[inline]
    fn mul_slice_u64(&mut self, c1: &[u64], rhs: u64) {
        self.chunks_.reserve(c1.len() + 1);
        let r = u128::from(rhs);
        let mut carry = 0_u128;
        for &limb in c1 {
            let prod = u128::from(limb) * r + carry;
            self.chunks_.push(prod as u64);
            carry = prod >> 64;
        }
        if carry != 0 {
            self.chunks_.push(carry as u64);
        }
        self.count_ = self.chunks_.len() as i32;
    }

    fn mul_slice(&mut self, c1: &[u64], c2: &[u64]) {
        let sz1 = c1.len();
        let sz2 = c2.len();
        if sz1 == 1 {
            self.mul_slice_u64(c2, c1[0]);
            return;
        }
        if sz2 == 1 {
            self.mul_slice_u64(c1, c2[0]);
            return;
        }
        self.chunks_.resize(sz1 + sz2, 0);
        let dst = self.chunks_.as_mut_slice();
        let a0 = u128::from(c1[0]);
        let mut carry = 0_u128;
        for (j, &c2_j) in c2.iter().enumerate() {
            let prod = a0 * u128::from(c2_j) + carry;
            dst[j] = prod as u64;
            carry = prod >> 64;
        }
        dst[sz2] = carry as u64;
        for (i, &c1_i) in c1.iter().enumerate().skip(1) {
            let ai = u128::from(c1_i);
            let mut carry = 0_u128;
            for (j, &c2_j) in c2.iter().enumerate() {
                let sum = ai * u128::from(c2_j) + u128::from(dst[i + j]) + carry;
                dst[i + j] = sum as u64;
                carry = sum >> 64;
            }
            dst[i + sz2] = carry as u64;
        }
        while self.chunks_.last() == Some(&0) {
            let _ = self.chunks_.pop();
        }
        self.count_ = self.chunks_.len() as i32;
    }
}
