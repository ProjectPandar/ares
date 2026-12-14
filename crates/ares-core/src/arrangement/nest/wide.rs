//! Exact 256-bit products of `u128` factors for the convex-NFP edge compare
//! (`geometry_traits_nfp.hpp:331-335`: the rational `lcos^2 / lsq` compare).
//! Each factor is at most 2^127 (a squared `i64` component sum), so the
//! product fits in 256 bits; comparing the full products keeps the order
//! exact for every scaled-integer point pair.

use std::cmp::Ordering;

/// Full `a * b` of two `u128` factors as little-endian `u64` limbs.
pub(crate) fn mul_u128(a: u128, b: u128) -> [u64; 4] {
    let a64 = [a as u64, (a >> 64) as u64];
    let b64 = [b as u64, (b >> 64) as u64];
    let mut out = [0u64; 4];
    for (i, &x) in a64.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &y) in b64.iter().enumerate() {
            let cur = u128::from(out[i + j]) + u128::from(x) * u128::from(y) + carry;
            out[i + j] = cur as u64;
            carry = cur >> 64;
        }
        out[i + 2] = (u128::from(out[i + 2]) + carry) as u64;
    }
    out
}

/// Most-significant-limb-first compare of two `mul_u128` results.
pub(crate) fn cmp_wide(a: &[u64; 4], b: &[u64; 4]) -> Ordering {
    for limb in (0..4).rev() {
        match a[limb].cmp(&b[limb]) {
            Ordering::Equal => {}
            non_equal => return non_equal,
        }
    }
    Ordering::Equal
}
