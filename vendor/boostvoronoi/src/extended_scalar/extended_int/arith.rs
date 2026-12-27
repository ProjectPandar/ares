// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_ctypes.hpp header file
//
//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)

use super::{ExtendedInt, INLINE_LIMBS};
use smallvec::SmallVec;
use std::cmp;

impl ExtendedInt {
    #[inline(always)]
    fn set_limbs(&mut self, limbs: &[u64], neg: bool) {
        self.chunks_ = SmallVec::from_slice(limbs);
        let len = limbs.len() as i32;
        self.count_ = if neg { -len } else { len };
    }

    /// Exact `self * 2` (`negate = false`) or `self * -2` (`negate = true`).
    #[inline]
    pub(crate) fn shl1_signed(&self, negate: bool) -> Self {
        let s = self.chunks_.as_slice();
        let n = s.len();
        if n == 0 {
            return Self::default();
        }
        let neg = (self.count_ < 0) ^ negate;
        let mut rv = Self::default();
        if n < INLINE_LIMBS {
            let mut buf = [0_u64; INLINE_LIMBS];
            let mut carry = 0_u64;
            for (i, &limb) in s.iter().enumerate() {
                buf[i] = (limb << 1) | carry;
                carry = limb >> 63;
            }
            let mut len = n;
            if carry != 0 {
                buf[len] = carry;
                len += 1;
            }
            rv.set_limbs(&buf[..len], neg);
            return rv;
        }
        rv.chunks_.resize(n + 1, 0);
        let dst = rv.chunks_.as_mut_slice();
        let mut carry = 0_u64;
        for (i, &limb) in s.iter().enumerate() {
            dst[i] = (limb << 1) | carry;
            carry = limb >> 63;
        }
        if carry != 0 {
            dst[n] = carry;
        } else {
            let _ = rv.chunks_.pop();
        }
        let len = rv.chunks_.len() as i32;
        rv.count_ = if neg { -len } else { len };
        rv
    }

    pub(super) fn add_slice(&mut self, c1: &[u64], c2: &[u64]) {
        let (big, small) = if c1.len() >= c2.len() {
            (c1, c2)
        } else {
            (c2, c1)
        };
        let sz1 = big.len();
        let sz2 = small.len();
        if sz1 == 1 {
            let (sum, ov) = big[0].overflowing_add(small[0]);
            if ov {
                self.set_limbs(&[sum, 1], false);
            } else {
                self.set_limbs(&[sum], false);
            }
            return;
        }
        if sz1 < INLINE_LIMBS {
            let mut buf = [0_u64; INLINE_LIMBS];
            let mut carry = 0_u64;
            for i in 0..sz2 {
                let (s1, ov1) = big[i].overflowing_add(small[i]);
                let (s2, ov2) = s1.overflowing_add(carry);
                buf[i] = s2;
                carry = u64::from(ov1 || ov2);
            }
            for i in sz2..sz1 {
                let (s, ov) = big[i].overflowing_add(carry);
                buf[i] = s;
                carry = u64::from(ov);
            }
            let mut len = sz1;
            if carry != 0 {
                buf[len] = carry;
                len += 1;
            }
            self.set_limbs(&buf[..len], false);
            return;
        }
        self.chunks_.resize(sz1 + 1, 0);
        let dst = self.chunks_.as_mut_slice();
        let mut carry = 0_u64;
        for i in 0..sz2 {
            let (s1, ov1) = big[i].overflowing_add(small[i]);
            let (s2, ov2) = s1.overflowing_add(carry);
            dst[i] = s2;
            carry = u64::from(ov1 || ov2);
        }
        for i in sz2..sz1 {
            let (s, ov) = big[i].overflowing_add(carry);
            dst[i] = s;
            carry = u64::from(ov);
        }
        if carry != 0 {
            dst[sz1] = carry;
        } else {
            let _ = self.chunks_.pop();
        }
        self.count_ = self.chunks_.len() as i32;
    }

    pub(super) fn dif_slice(&mut self, c1: &[u64], c2: &[u64]) {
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
        if n == 1 {
            self.set_limbs(&[big[0] - small[0]], neg);
            return;
        }
        let m = small.len().min(n);
        if n <= INLINE_LIMBS {
            let mut buf = [0_u64; INLINE_LIMBS];
            let mut borrow = 0_u64;
            for i in 0..m {
                let (d1, b1) = big[i].overflowing_sub(small[i]);
                let (d2, b2) = d1.overflowing_sub(borrow);
                buf[i] = d2;
                borrow = u64::from(b1 || b2);
            }
            for i in m..n {
                let (d, b) = big[i].overflowing_sub(borrow);
                buf[i] = d;
                borrow = u64::from(b);
            }
            let mut len = n;
            while len > 0 && buf[len - 1] == 0 {
                len -= 1;
            }
            self.set_limbs(&buf[..len], neg);
            return;
        }
        self.chunks_.resize(n, 0);
        let dst = self.chunks_.as_mut_slice();
        let mut borrow = 0_u64;
        for i in 0..m {
            let (d1, b1) = big[i].overflowing_sub(small[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            dst[i] = d2;
            borrow = u64::from(b1 || b2);
        }
        for i in m..n {
            let (d, b) = big[i].overflowing_sub(borrow);
            dst[i] = d;
            borrow = u64::from(b);
        }
        while self.chunks_.last() == Some(&0) {
            let _ = self.chunks_.pop();
        }
        let len = self.chunks_.len() as i32;
        self.count_ = if neg { -len } else { len };
    }

    #[inline]
    pub(super) fn mul_slice_u64(&mut self, c1: &[u64], rhs: u64) {
        let sz1 = c1.len();
        if sz1 == 1 {
            let prod = u128::from(c1[0]) * u128::from(rhs);
            let hi = (prod >> 64) as u64;
            if hi != 0 {
                self.set_limbs(&[prod as u64, hi], false);
            } else {
                self.set_limbs(&[prod as u64], false);
            }
            return;
        }
        let r = u128::from(rhs);
        if sz1 < INLINE_LIMBS {
            let mut buf = [0_u64; INLINE_LIMBS];
            let mut carry = 0_u128;
            for (i, &limb) in c1.iter().enumerate() {
                let prod = u128::from(limb) * r + carry;
                buf[i] = prod as u64;
                carry = prod >> 64;
            }
            let mut len = sz1;
            if carry != 0 {
                buf[len] = carry as u64;
                len += 1;
            }
            self.set_limbs(&buf[..len], false);
            return;
        }
        self.chunks_.resize(sz1 + 1, 0);
        let dst = self.chunks_.as_mut_slice();
        let mut carry = 0_u128;
        for (i, &limb) in c1.iter().enumerate() {
            let prod = u128::from(limb) * r + carry;
            dst[i] = prod as u64;
            carry = prod >> 64;
        }
        if carry != 0 {
            dst[sz1] = carry as u64;
        } else {
            let _ = self.chunks_.pop();
        }
        self.count_ = self.chunks_.len() as i32;
    }

    pub(super) fn mul_slice(&mut self, c1: &[u64], c2: &[u64]) {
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
        let out_len = sz1 + sz2;
        if out_len <= INLINE_LIMBS {
            let mut buf = [0_u64; INLINE_LIMBS];
            schoolbook_mul(c1, c2, &mut buf[..out_len]);
            let mut len = out_len;
            while len > 0 && buf[len - 1] == 0 {
                len -= 1;
            }
            self.set_limbs(&buf[..len], false);
            return;
        }
        self.chunks_.resize(out_len, 0);
        schoolbook_mul(c1, c2, self.chunks_.as_mut_slice());
        while self.chunks_.last() == Some(&0) {
            let _ = self.chunks_.pop();
        }
        self.count_ = self.chunks_.len() as i32;
    }
}

#[inline]
fn schoolbook_mul(c1: &[u64], c2: &[u64], dst: &mut [u64]) {
    let sz2 = c2.len();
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
}
