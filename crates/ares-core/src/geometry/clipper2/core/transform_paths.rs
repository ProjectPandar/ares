// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

/// Translate a point by dx, dy
/// Direct port from clipper.core.h line 975
#[inline]
pub fn translate_point<T>(pt: &Point<T>, dx: f64, dy: f64) -> Point<T>
where
    T: Copy + ToF64 + FromF64 + Num,
{
    Point {
        x: T::from_f64(pt.x.to_f64() + dx),
        y: T::from_f64(pt.y.to_f64() + dy),

        z: pt.z,
    }
}

/// Reflect a point about a pivot point
/// Direct port from clipper.core.h line 986
#[inline]
pub fn reflect_point<T>(pt: &Point<T>, pivot: &Point<T>) -> Point<T>
where
    T: Num + Copy,
{
    Point {
        x: pivot.x + (pivot.x - pt.x),
        y: pivot.y + (pivot.y - pt.y),

        z: pt.z,
    }
}

#[cfg(any(test, all(target_arch = "x86_64", not(target_feature = "sse4.1"))))]
#[inline]
fn nearbyint_f64_two52(x: f64) -> f64 {
    const TWO_52: f64 = 4_503_599_627_370_496.0;
    let abs = x.abs();
    if abs < TWO_52 {
        ((abs + TWO_52) - TWO_52).copysign(x)
    } else {
        x
    }
}

/// `clipper.engine.cpp:120–127`: inputs are finite engine slopes/displacements.
/// On `x86_64` without SSE4.1 `roundsd`, `f64::round_ties_even` calls glibc `rint`;
/// the IEEE-754 `2^52` formula stays inline in SSE2 registers and is bit-identical
/// to `f64::round_ties_even` for all `f64` values (preserving `-0.0`, ties-to-even,
/// `|x| >= 2^52`, `±inf`, and `NaN`).
#[inline]
pub fn nearbyint_f64(x: f64) -> f64 {
    #[cfg(all(target_arch = "x86_64", not(target_feature = "sse4.1")))]
    {
        nearbyint_f64_two52(x)
    }
    #[cfg(not(all(target_arch = "x86_64", not(target_feature = "sse4.1"))))]
    {
        x.round_ties_even()
    }
}

/// Get the sign of the cross product of vectors (pt1->pt2) and (pt2->pt3)
/// Uses high-precision 128-bit arithmetic for exact results with i64 coordinates
/// Direct port from clipper.core.h line 753
#[inline]
pub fn cross_product_sign(pt1: Point64, pt2: Point64, pt3: Point64) -> i32 {
    // Use i128 for exact arithmetic (available on all Rust platforms)
    let a = pt2.x as i128 - pt1.x as i128;
    let b = pt3.y as i128 - pt2.y as i128;
    let c = pt2.y as i128 - pt1.y as i128;
    let d = pt3.x as i128 - pt2.x as i128;

    let ab = a * b;
    let cd = c * d;

    if ab > cd {
        1
    } else if ab < cd {
        -1
    } else {
        0
    }
}

/// Check if two line segments intersect
/// Direct port from clipper.core.h line 1003 - parametric algorithm
#[inline]
pub fn segments_intersect(
    seg1a: Point64,
    seg1b: Point64,
    seg2a: Point64,
    seg2b: Point64,
    inclusive: bool,
) -> bool {
    let dy1 = (seg1b.y - seg1a.y) as f64;
    let dx1 = (seg1b.x - seg1a.x) as f64;
    let dy2 = (seg2b.y - seg2a.y) as f64;
    let dx2 = (seg2b.x - seg2a.x) as f64;
    let cp = dy1 * dx2 - dy2 * dx1;
    if cp == 0.0 {
        return false; // parallel segments
    }

    if inclusive {
        let t = (seg1a.x - seg2a.x) as f64 * dy2 - (seg1a.y - seg2a.y) as f64 * dx2;
        if t == 0.0 {
            return true;
        }
        if t > 0.0 {
            if cp < 0.0 || t > cp {
                return false;
            }
        } else if cp > 0.0 || t < cp {
            return false;
        }
        let t = (seg1a.x - seg2a.x) as f64 * dy1 - (seg1a.y - seg2a.y) as f64 * dx1;
        if t == 0.0 {
            return true;
        }
        if t > 0.0 {
            cp > 0.0 && t <= cp
        } else {
            cp < 0.0 && t >= cp
        }
    } else {
        let t = (seg1a.x - seg2a.x) as f64 * dy2 - (seg1a.y - seg2a.y) as f64 * dx2;
        if t == 0.0 {
            return false;
        }
        if t > 0.0 {
            if cp < 0.0 || t >= cp {
                return false;
            }
        } else if cp > 0.0 || t <= cp {
            return false;
        }
        let t = (seg1a.x - seg2a.x) as f64 * dy1 - (seg1a.y - seg2a.y) as f64 * dx1;
        if t == 0.0 {
            return false;
        }
        if t > 0.0 {
            cp > 0.0 && t < cp
        } else {
            cp < 0.0 && t > cp
        }
    }
}

/// `clipper.core.h:1052–1072`: convert the displacement before coordinate addition.
#[inline]
pub fn get_closest_point_on_segment<T>(off_pt: Point<T>, seg1: Point<T>, seg2: Point<T>) -> Point<T>
where
    T: Copy + ToF64 + FromF64 + Num + PartialEq,
{
    if seg1.x == seg2.x && seg1.y == seg2.y {
        return seg1;
    }
    let dx = (seg2.x - seg1.x).to_f64();
    let dy = (seg2.y - seg1.y).to_f64();
    let mut q = ((off_pt.x - seg1.x).to_f64() * dx + (off_pt.y - seg1.y).to_f64() * dy)
        / (sqr(dx) + sqr(dy));
    q = q.clamp(0.0, 1.0);
    let (dx, dy) = if T::is_integral() {
        (nearbyint_f64(q * dx), nearbyint_f64(q * dy))
    } else {
        (q * dx, q * dy)
    };
    Point::new(seg1.x + T::from_f64(dx), seg1.y + T::from_f64(dy))
}

/// `clipper.core.h:834–846`.
#[inline]
pub fn perpendic_dist_from_line_sqrd<T>(pt: Point<T>, line1: Point<T>, line2: Point<T>) -> f64
where
    T: Num + Copy + ToF64,
{
    let a = (pt.x - line1.x).to_f64();
    let b = (pt.y - line1.y).to_f64();
    let c = (line2.x - line1.x).to_f64();
    let d = (line2.y - line1.y).to_f64();
    if c == 0.0 && d == 0.0 {
        return 0.0;
    }
    sqr(a * d - c * b) / (c * c + d * d)
}

#[cfg(test)]
mod tests {
    use super::nearbyint_f64_two52;

    #[test]
    fn nearbyint_two52_matches_round_ties_even_bit_for_bit() {
        const TWO_52: f64 = 4_503_599_627_370_496.0;
        let cases = [
            0.0,
            -0.0,
            f64::from_bits(1),
            -f64::from_bits(1),
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            0.5_f64.next_down(),
            -0.5_f64.next_down(),
            0.5,
            -0.5,
            0.5_f64.next_up(),
            -0.5_f64.next_up(),
            1.5,
            -1.5,
            2.5,
            -2.5,
            3.5,
            -3.5,
            123_456_789.5,
            -123_456_789.5,
            123_456_788.5,
            -123_456_788.5,
            TWO_52 - 1.5,
            -(TWO_52 - 1.5),
            TWO_52 - 1.0,
            -(TWO_52 - 1.0),
            TWO_52 - 0.5,
            -(TWO_52 - 0.5),
            TWO_52,
            -TWO_52,
            TWO_52 + 1.0,
            -(TWO_52 + 1.0),
            1e20,
            -1e20,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        for x in cases {
            assert_eq!(
                nearbyint_f64_two52(x).to_bits(),
                x.round_ties_even().to_bits(),
                "bit mismatch for {x:?}"
            );
        }
        assert!(nearbyint_f64_two52(f64::NAN).is_nan());
    }
}
