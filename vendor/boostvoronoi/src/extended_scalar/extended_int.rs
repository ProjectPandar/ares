// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_ctypes.hpp header file
//
//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)

// Ported from C++ boost 1.76.0 to Rust in 2020/2021 by Eadf (github.com/eadf)

//! Utilities for big integers. Supports next set of arithmetic operations: +, -, *.

use crate::cast;
use num_traits::{One, PrimInt as InputType, Zero};
use smallvec::SmallVec;

mod arith;
#[cfg(test)]
mod extendedint_tests;
mod ops;

/// Inline limb capacity in 64-bit words (`6 * 64 = 384` bits, packing
/// `ExtendedInt` into a single 64-byte cache line while spilling cleanly to
/// the heap beyond 384 bits).
pub(super) const INLINE_LIMBS: usize = 6;

/// Stack-allocated big integer class with heap spillover beyond 384 bits.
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
            rv.chunks_ = SmallVec::from_slice(&[that.unsigned_abs()]);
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
    /// Construct an `ExtendedInt` from an `i128` without heap allocation.
    #[inline]
    pub fn from_i128(value: i128) -> Self {
        if value == 0 {
            return Self::zero();
        }
        let magnitude = value.unsigned_abs();
        let low = magnitude as u64;
        let high = (magnitude >> 64) as u64;
        let mut chunks = SmallVec::new();
        chunks.push(low);
        let len = if high != 0 {
            chunks.push(high);
            2
        } else {
            1
        };
        Self {
            chunks_: chunks,
            count_: if value < 0 { -len } else { len },
        }
    }

    /// Return the mantissa and exponent components of this integer.
    /// `value` ≈ `mantissa` * 2^`exponent`, bit-identical to upstream 32-bit chunk `p()`.
    #[inline]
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
            self.chunks_ = e2.chunks_.clone();
            self.count_ = e2.count_;
            return;
        }
        if e2.count_ == 0 {
            self.chunks_ = e1.chunks_.clone();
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
            self.chunks_ = e2.chunks_.clone();
            self.count_ = -e2.count_;
            return;
        }
        if e2.count_ == 0 {
            self.chunks_ = e1.chunks_.clone();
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
}
