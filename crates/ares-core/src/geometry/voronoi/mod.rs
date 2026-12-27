//! Geometry/Voronoi.cpp default segment constructor; indexed local ownership.
mod cell_range;
mod detect;
mod diagram;
mod planarity;
mod predicates;
mod rotation;

use crate::geometry::Line;
use boostvoronoi::{
    BvError,
    prelude::{Builder, Line as BvLine},
};
pub(crate) use diagram::Diagram;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Issue {
    None,
    NonFiniteVertex,
    MissingVertex,
    NonPlanar,
    IntersectingSegment,
    ParabolaWithoutFocus,
    Unknown,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    NotNeeded,
    Successful,
    Unsuccessful,
    Unknown,
}

fn raw(lines: &[Line]) -> Result<boostvoronoi::prelude::Diagram, BvError> {
    Builder::<i64>::default()
        .with_segments(
            lines
                .iter()
                .map(|l| BvLine::from([l.a.x(), l.a.y(), l.b.x(), l.b.y()])),
        )?
        .build()
}

pub(crate) fn build(lines: &[Line]) -> Result<Diagram, BvError> {
    let mut output = Diagram::new(raw(lines)?, false);
    output.issue = detect::issues(&output, lines);
    if output.issue == Issue::None {
        output.state = State::NotNeeded;
        return Ok(output);
    }
    // Voronoi.cpp248-261: ordered attempts, including remapping on failed attempts.
    for divisor in [6.0, 5.0, 7.0, 11.0] {
        let angle = std::f64::consts::PI / divisor;
        let rotated = rotation::sites(lines, angle);
        output = Diagram::new(raw(&rotated)?, true);
        output.issue = detect::issues(&output, &rotated);
        rotation::remap(&mut output, &rotated, lines, angle);
        if output.issue == Issue::None {
            output.state = State::Successful;
            return Ok(output);
        }
    }
    output.state = State::Unsuccessful;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use boostvoronoi::extended_scalar::{
        extended_exp_fpt::ExtendedExponentFpt, extended_int::ExtendedInt,
    };

    fn add_u32(a: &[u32], b: &[u32]) -> Vec<u32> {
        let n = a.len().max(b.len());
        let mut out = Vec::with_capacity(n + 1);
        let mut carry = 0_u64;
        for i in 0..n {
            let sum =
                u64::from(*a.get(i).unwrap_or(&0)) + u64::from(*b.get(i).unwrap_or(&0)) + carry;
            out.push(sum as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        out
    }

    fn sub_u32(a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut out = Vec::with_capacity(a.len());
        let mut borrow = 0_i64;
        for (i, &ai) in a.iter().enumerate() {
            let diff = i64::from(ai) - i64::from(*b.get(i).unwrap_or(&0)) - borrow;
            if diff < 0 {
                out.push((diff + (1_i64 << 32)) as u32);
                borrow = 1;
            } else {
                out.push(diff as u32);
                borrow = 0;
            }
        }
        while out.last() == Some(&0) {
            out.pop();
        }
        out
    }

    fn mul_u32(a: &[u32], b: &[u32]) -> Vec<u32> {
        if a.is_empty() || b.is_empty() {
            return Vec::new();
        }
        let mut out = vec![0_u32; a.len() + b.len()];
        for (i, &ai) in a.iter().enumerate() {
            let mut carry = 0_u64;
            for (j, &bj) in b.iter().enumerate() {
                let sum = u64::from(ai) * u64::from(bj) + u64::from(out[i + j]) + carry;
                out[i + j] = sum as u32;
                carry = sum >> 32;
            }
            out[i + b.len()] = carry as u32;
        }
        while out.last() == Some(&0) {
            out.pop();
        }
        out
    }

    fn ref_p_u32(limbs: &[u32], neg: bool) -> (f64, i32) {
        let sep = 0x1_0000_0000_u64 as f64;
        let mut rv = (0.0_f64, 0_i32);
        match limbs.len() {
            0 => return rv,
            1 => rv.0 = f64::from(limbs[0]),
            2 => rv.0 = f64::from(limbs[1]) * sep + f64::from(limbs[0]),
            len => {
                for &v in limbs.iter().rev().take(3) {
                    rv.0 *= sep;
                    rv.0 += f64::from(v);
                }
                rv.1 = ((len - 3) << 5) as i32;
            }
        }
        if neg {
            rv.0 = -rv.0;
        }
        rv
    }

    #[test]
    fn extended_int_matches_32bit_reference_and_spills_past_2048_bits() {
        let zero = ExtendedInt::default();
        assert!(zero.is_zero());
        assert_eq!(zero.p(), (0.0, 0));

        let min_i64 = ExtendedInt::from(i64::MIN);
        assert!(min_i64.is_neg());
        assert_eq!(min_i64.p(), ref_p_u32(&[0, 0x8000_0000], true));
        let cancel = &min_i64 + &ExtendedInt::from(i64::MAX) + ExtendedInt::from(1_i32);
        assert!(cancel.is_zero());
        assert_eq!(cancel.p(), (0.0, 0));

        let base_val = 0x5A5A_1234_9876_FEDC_i64;
        let base_limbs = [base_val as u32, (base_val as u64 >> 32) as u32];
        let base = ExtendedInt::from(base_val);
        let mut acc = ExtendedInt::from(1_i32);
        let mut ref_acc = vec![1_u32];

        for step in 0..40 {
            acc = &acc * &base;
            ref_acc = mul_u32(&ref_acc, &base_limbs);
            if step % 3 == 0 {
                acc = &acc + &ExtendedInt::from(0x7FFF_FFFF_i32);
                ref_acc = add_u32(&ref_acc, &[0x7FFF_FFFF]);
            } else if step % 3 == 1 {
                acc = &acc - &ExtendedInt::from(0x1234_5678_i32);
                ref_acc = sub_u32(&ref_acc, &[0x1234_5678]);
            }
            let expected = ref_p_u32(&ref_acc, false);
            assert_eq!(acc.p().0.to_bits(), expected.0.to_bits());
            assert_eq!(acc.p().1, expected.1);

            let neg = -acc.clone();
            let expected_neg = ref_p_u32(&ref_acc, true);
            assert_eq!(neg.p().0.to_bits(), expected_neg.0.to_bits());
            assert_eq!(neg.p().1, expected_neg.1);

            let scaled = acc.clone() * (-17_i32);
            let ref_scaled = mul_u32(&ref_acc, &[17]);
            let expected_scaled = ref_p_u32(&ref_scaled, true);
            assert_eq!(scaled.p().0.to_bits(), expected_scaled.0.to_bits());
            assert_eq!(scaled.p().1, expected_scaled.1);
        }
        assert!(acc.size() > 32);
        assert!((&acc - &acc).is_zero());
    }

    #[test]
    fn extended_int_inline_to_heap_spill_matches_reference() {
        let huge = ExtendedInt::from(i64::MAX);
        // Walk across the 6-limb (384-bit) inline-to-heap boundary: sizes 1..10.
        let mut x = huge.clone();
        let mut ref_x = vec![i64::MAX as u32, (i64::MAX as u64 >> 32) as u32];
        for _ in 0..10 {
            let neg_x = -x.clone();
            let doubled = &x + &x;
            let ref_doubled = add_u32(&ref_x, &ref_x);
            assert_eq!(
                doubled.p().0.to_bits(),
                ref_p_u32(&ref_doubled, false).0.to_bits()
            );
            assert_eq!(doubled.p().1, ref_p_u32(&ref_doubled, false).1);

            let by_two = x.clone() * 2_i32;
            assert_eq!(by_two.p().0.to_bits(), doubled.p().0.to_bits());
            assert_eq!(by_two.p().1, doubled.p().1);

            let by_neg_two = x.clone() * (-2_i32);
            assert_eq!(
                by_neg_two.p().0.to_bits(),
                (-doubled.clone()).p().0.to_bits()
            );
            assert_eq!(by_neg_two.p().1, (-doubled).p().1);

            let diff = &(&x + &ExtendedInt::from(7_i32)) - &x;
            assert_eq!(diff.p(), (7.0, 0));
            assert!((&x + &neg_x).is_zero());

            let sq = &x * &huge;
            let ref_sq = mul_u32(&ref_x, &[i64::MAX as u32, (i64::MAX as u64 >> 32) as u32]);
            let exp_sq = ref_p_u32(&ref_sq, false);
            assert_eq!(sq.p().0.to_bits(), exp_sq.0.to_bits());
            assert_eq!(sq.p().1, exp_sq.1);
            x = sq;
            ref_x = ref_sq;
        }
        assert!(x.size() > 6);
    }

    #[test]
    fn extended_int_from_i128_and_shift_identities_match_reference() {
        fn from_i128_ref(value: i128) -> (f64, i32) {
            let magnitude = value.unsigned_abs();
            let limbs = [
                magnitude as u32,
                (magnitude >> 32) as u32,
                (magnitude >> 64) as u32,
                (magnitude >> 96) as u32,
            ];
            let mut len = limbs.len();
            while len > 0 && limbs[len - 1] == 0 {
                len -= 1;
            }
            ref_p_u32(&limbs[..len], value < 0)
        }

        let samples = [
            0_i128,
            1,
            -1,
            i128::from(i64::MAX),
            i128::from(i64::MIN),
            i128::from(u64::MAX),
            -i128::from(u64::MAX),
            1_i128 << 100,
            -(1_i128 << 100),
            i128::MAX,
            i128::MIN,
        ];
        for value in samples {
            let got = ExtendedInt::from_i128(value).p();
            let expected = from_i128_ref(value);
            assert_eq!(got.0.to_bits(), expected.0.to_bits(), "value={value}");
            assert_eq!(got.1, expected.1, "value={value}");
        }

        let lhs = -(1_i128 << 100) + 0x1234_5678_9abc_def0;
        let rhs = (1_i128 << 99) - 77;
        let sum = &ExtendedInt::from_i128(lhs) + &ExtendedInt::from_i128(rhs);
        let expected = from_i128_ref(lhs + rhs);
        assert_eq!(sum.p().0.to_bits(), expected.0.to_bits());
        assert_eq!(sum.p().1, expected.1);

        let dx = ExtendedInt::from_i128(0x1234_5678_9abc_def1);
        let dy = ExtendedInt::from_i128(-0x0fed_cba9_8765_4321);
        let a0 = ExtendedInt::from_i128(17);
        let a1 = ExtendedInt::from_i128(-23);
        let b0 = ExtendedInt::from_i128(31);
        let b1 = ExtendedInt::from_i128(-41);
        let old_dot = -(&a1 * &dx) - (&b1 * &dy);
        let dot1 = &dx * &a1 + &dy * &b1;
        let neg_dot1 = -dot1.clone();
        assert_eq!(old_dot.p().0.to_bits(), neg_dot1.p().0.to_bits());
        assert_eq!(old_dot.p().1, neg_dot1.p().1);
        let cross0 = &a0 * &dy - &b0 * &dx;
        let cross1 = &a1 * &dy - &b1 * &dx;
        let old_b3 = ExtendedInt::from(-2_i32) * &cross0 * &cross1;
        let new_b3 = -(&cross0 * &cross1 * &ExtendedInt::from(2_i32));
        assert_eq!(old_b3.p().0.to_bits(), new_b3.p().0.to_bits());
        assert_eq!(old_b3.p().1, new_b3.p().1);
        let base = ExtendedInt::from_i128(-0x5555_aaaa_1234_5678);
        let old_quad = &base * &ExtendedInt::from(4_i32);
        let new_quad = &(&base * &ExtendedInt::from(2_i32)) * &ExtendedInt::from(2_i32);
        assert_eq!(old_quad.p().0.to_bits(), new_quad.p().0.to_bits());
        assert_eq!(old_quad.p().1, new_quad.p().1);
    }

    fn ref_frexp(val: f64) -> (f64, i32) {
        if val == 0.0 || !val.is_finite() {
            return (val, 0);
        }
        let mut mant = val;
        let mut exp = 0_i32;
        while mant.abs() >= 1.0 {
            mant *= 0.5;
            exp += 1;
        }
        while mant.abs() < 0.5 {
            mant *= 2.0;
            exp -= 1;
        }
        (mant, exp)
    }

    #[test]
    fn extended_exp_fpt_frexp_matches_ieee754_reference_bit_for_bit() {
        let samples = [
            0.0_f64,
            -0.0_f64,
            f64::from_bits(1),
            -f64::from_bits(1),
            f64::from_bits(0x000f_ffff_ffff_ffff),
            -f64::from_bits(0x000f_ffff_ffff_ffff),
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            0.25,
            -0.25,
            0.5,
            -0.5,
            1.0,
            -1.0,
            1.5,
            -1.5,
            2.0,
            -2.0,
            std::f64::consts::PI,
            -std::f64::consts::PI,
            1e-200,
            -1e-200,
            1e200,
            -1e200,
            f64::MAX,
            f64::MIN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ];
        for x in samples {
            let (exp_mant, exp_e) = ref_frexp(x);
            let from_x = ExtendedExponentFpt::from(x);
            if x.is_nan() {
                assert!(from_x.val().is_nan());
                assert_eq!(from_x.exp(), 0);
                continue;
            }
            assert_eq!(from_x.val().to_bits(), exp_mant.to_bits(), "val for {x:e}");
            assert_eq!(from_x.exp(), exp_e, "exp for {x:e}");
            if x.is_finite() {
                assert_eq!(from_x.d().to_bits(), x.to_bits(), "roundtrip for {x:e}");
            }
            for shift in [-37_i32, 0, 19] {
                let shifted = ExtendedExponentFpt::new(x, shift);
                assert_eq!(shifted.val().to_bits(), exp_mant.to_bits());
                assert_eq!(shifted.exp(), shift + exp_e);
            }
        }
    }
}
