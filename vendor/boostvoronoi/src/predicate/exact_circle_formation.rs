// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_predicates.hpp header file

//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)

// See http://www.boost.org for updates, documentation, and revision history of C++ code.

// Ported from C++ boost 1.76.0 to Rust in 2020/2021 by Eadf (github.com/eadf)

//! Evaluation of circle events using high-precision library.

use crate::circle_event::CircleEvent;
use crate::extended_scalar::extended_exp_fpt as ef;
use crate::extended_scalar::extended_int::ExtendedInt;
use crate::extended_scalar::robust_sqrt_expr as rf;
use crate::site_event as vse;
use crate::{InputType, cast, geometry::Point, predicate::SiteIndex, t, tln};
use num_traits::{One, Zero};

mod pss;
mod sss;
pub(crate) use sss::sss;

#[derive(Clone, Copy)]
pub(crate) struct Recompute {
    pub(crate) c_x: bool,
    pub(crate) c_y: bool,
    pub(crate) lower_x: bool,
}

#[inline]
fn coord_diff<I: InputType>(lhs: I, rhs: I) -> ExtendedInt {
    let lhs = i128::from(cast::<I, i64>(lhs));
    let rhs = i128::from(cast::<I, i64>(rhs));
    ExtendedInt::from_i128(lhs - rhs)
}

#[inline]
fn coord_sum<I: InputType>(lhs: I, rhs: I) -> ExtendedInt {
    let lhs = i128::from(cast::<I, i64>(lhs));
    let rhs = i128::from(cast::<I, i64>(rhs));
    ExtendedInt::from_i128(lhs + rhs)
}

#[inline]
fn coord_double<I: InputType>(value: I) -> ExtendedInt {
    ExtendedInt::from_i128(i128::from(cast::<I, i64>(value)) * 2)
}

#[inline]
fn coord_sum_minus_double<I: InputType>(first: I, second: I, subtract: I) -> ExtendedInt {
    let first = i128::from(cast::<I, i64>(first));
    let second = i128::from(cast::<I, i64>(second));
    let subtract = i128::from(cast::<I, i64>(subtract));
    ExtendedInt::from_i128(first + second - subtract - subtract)
}

/// Recompute parameters of the point, point, point circle event using high-precision library.
pub(crate) fn ppp<I: InputType>(
    point1: Point<I>,
    point2: Point<I>,
    point3: Point<I>,
    circle: &mut CircleEvent,
    recompute_c_x: bool,
    recompute_c_y: bool,
    recompute_lower_x: bool,
) {
    let dif_x = [
        coord_diff(point1.x, point2.x),
        coord_diff(point2.x, point3.x),
        coord_diff(point1.x, point3.x),
    ];

    let dif_y = [
        coord_diff(point1.y, point2.y),
        coord_diff(point2.y, point3.y),
        coord_diff(point1.y, point3.y),
    ];

    let sum_x = [coord_sum(point1.x, point2.x), coord_sum(point2.x, point3.x)];
    let sum_y = [coord_sum(point1.y, point2.y), coord_sum(point2.y, point3.y)];

    let inv_denom = {
        let tmp = &dif_x[0] * &dif_y[1] - &dif_x[1] * &dif_y[0];
        ef::ExtendedExponentFpt::from(0.5) / ef::ExtendedExponentFpt::from(tmp)
    };
    let numer1: ExtendedInt = &dif_x[0] * &sum_x[0] + &dif_y[0] * &sum_y[0];
    let numer2: ExtendedInt = &dif_x[1] * &sum_x[1] + &dif_y[1] * &sum_y[1];

    if recompute_c_x || recompute_lower_x {
        let c_x: ExtendedInt = &numer1 * &dif_y[1] - &numer2 * &dif_y[0];
        circle.set_x_xf(ef::ExtendedExponentFpt::from(&c_x) * inv_denom);

        if recompute_lower_x {
            // Evaluate radius of the circle.
            let sqr_r: ExtendedInt = (&dif_x[0] * &dif_x[0] + &dif_y[0] * &dif_y[0])
                * (&dif_x[1] * &dif_x[1] + &dif_y[1] * &dif_y[1])
                * (&dif_x[2] * &dif_x[2] + &dif_y[2] * &dif_y[2]);
            let r = ef::ExtendedExponentFpt::from(&sqr_r).sqrt();

            // If c_x >= 0 then lower_x = c_x + r,
            // else lower_x = (c_x * c_x - r * r) / (c_x - r).
            // To guarantee epsilon relative error.

            // this value will be invalid after call to set_lower_x()
            let tmp_circle_x = circle.x_as_xf();

            if !tmp_circle_x.is_neg() {
                if !inv_denom.is_neg() {
                    circle.set_lower_x_xf(tmp_circle_x + r * inv_denom);
                } else {
                    circle.set_lower_x_xf(tmp_circle_x - r * inv_denom);
                }
            } else {
                let numer: ExtendedInt = &c_x * &c_x - &sqr_r;
                let lower_x = ef::ExtendedExponentFpt::from(numer) * inv_denom
                    / (ef::ExtendedExponentFpt::from(c_x) + r);
                circle.set_lower_x_xf(lower_x);
            }
        }
    }

    if recompute_c_y {
        let c_y: ExtendedInt = &numer2 * &dif_x[0] - &numer1 * &dif_x[1];
        circle.set_y_xf(ef::ExtendedExponentFpt::from(c_y) * inv_denom);
    }
    #[cfg(feature = "console_debug")]
    {
        tln!(
            "ppp(x:{:.12}, y:{:.12}, lx:{:.12})",
            circle.x(),
            circle.y(),
            circle.lower_x()
        );
    }
}

/// Recompute parameters of the point, point, segment circle event using high-precision library.
pub(crate) fn pps<I: InputType>(
    point1: Point<I>,
    point2: Point<I>,
    site3: &vse::SiteEvent<I>,
    segment_index: SiteIndex,
    c_event: &mut CircleEvent,
    recompute_c_x: bool,
    recompute_c_y: bool,
    recompute_lower_x: bool,
) {
    tln!(
        "->pps site1:{:?} site2:{:?} site3:{:?}",
        point1,
        point2,
        site3
    );
    t!(
        "  segment_index:{:?} recompute_c_x:{}",
        segment_index,
        recompute_c_x
    );
    tln!(
        " recompute_c_y:{} recompute_lower_x:{}",
        recompute_c_y,
        recompute_lower_x
    );

    // Todo: is 5 the correct size?
    let mut ca: [ExtendedInt; 5] = [
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
    ];
    let mut cb: [ExtendedInt; 5] = [
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
    ];
    let line_a = coord_diff(site3.y1(), site3.y0());
    let line_b = coord_diff(site3.x0(), site3.x1());
    let segm_len = &line_a * &line_a + &line_b * &line_b;
    let vec_x = coord_diff(point2.y, point1.y);
    let vec_y = coord_diff(point1.x, point2.x);
    let sum_x = coord_sum(point1.x, point2.x);
    let sum_y = coord_sum(point1.y, point2.y);
    let teta: ExtendedInt = &line_a * &vec_x + &line_b * &vec_y;
    let mut denom: ExtendedInt = &vec_x * &line_b - &vec_y * &line_a;

    let mut dif0 = coord_diff(site3.y1(), point1.y);
    let mut dif1 = coord_diff(point1.x, site3.x1());
    let a: ExtendedInt = &line_a * &dif1 - &line_b * &dif0;

    dif0 = coord_diff(site3.y1(), point2.y);
    dif1 = coord_diff(point2.x, site3.x1());
    let b = &line_a * &dif1 - &line_b * &dif0;
    let sum_ab = &a + &b;
    tln!("a:{:?} b:{:?} denom:{:?}", a, b, denom);

    if denom.is_zero() {
        let numer: ExtendedInt = &teta * &teta - &sum_ab * &sum_ab;
        denom = &teta * &sum_ab;
        let doubled_denom = denom.shl1_signed(false);
        ca[0] = (&doubled_denom * &sum_x) + (&numer * &vec_x);
        cb[0] = segm_len.clone();
        ca[1] = (&doubled_denom * &sum_ab) + (&numer * &teta);
        cb[1] = ExtendedInt::one();
        ca[2] = (&doubled_denom * &sum_y) + (&numer * &vec_y);
        let inv_denom = ef::ExtendedExponentFpt::from(1f64) / ef::ExtendedExponentFpt::from(&denom);
        if recompute_c_x {
            c_event.set_x_xf(ef::ExtendedExponentFpt::from(&ca[0]) * inv_denom / 4_f64);
        }
        if recompute_c_y {
            c_event.set_y_xf(ef::ExtendedExponentFpt::from(&ca[2]) * inv_denom / 4_f64);
        }
        if recompute_lower_x {
            c_event.set_lower_x_xf(
                rf::eval2(&ca, &cb) * inv_denom * 0.25f64
                    / (ef::ExtendedExponentFpt::from(&segm_len).sqrt()),
            );
        }
        return;
    }

    let denom_sq = &denom * &denom;
    let teta_sq = &teta * &teta;
    let teta_sq_plus_denom_sq = &teta_sq + &denom_sq;
    let teta_sum_ab = &teta * &sum_ab;
    let det = (&teta_sq_plus_denom_sq * &a * &b)
        .shl1_signed(false)
        .shl1_signed(false);
    let mut inv_denom_sqr =
        ef::ExtendedExponentFpt::from(1f64) / ef::ExtendedExponentFpt::from(&denom);
    inv_denom_sqr = inv_denom_sqr * inv_denom_sqr;
    tln!("det:{:?} inv_denom_sqr:{:.12}", det, inv_denom_sqr.d());

    if recompute_c_x || recompute_lower_x {
        ca[0] = &sum_x * &denom_sq + &teta_sum_ab * &vec_x;
        cb[0] = ExtendedInt::from(1_i32);
        ca[1] = if segment_index == SiteIndex::Two {
            -vec_x
        } else {
            vec_x
        };
        cb[1] = det.clone();
        if recompute_c_x {
            c_event.set_x_xf(rf::eval2(&ca, &cb) * inv_denom_sqr * 0.5f64);
        }
    }

    if recompute_c_y || recompute_lower_x {
        ca[2] = &sum_y * &denom_sq + &teta_sum_ab * &vec_y;
        cb[2] = ExtendedInt::one();
        ca[3] = if segment_index == SiteIndex::Two {
            -vec_y
        } else {
            vec_y
        };
        cb[3] = det.clone();
        if recompute_c_y {
            c_event.set_y_xf(rf::eval2(&ca[2..], &cb[2..]) * inv_denom_sqr * 0.5f64);
        }
    }

    if recompute_lower_x {
        cb[0] = segm_len.clone();
        cb[1] = &det * &segm_len;
        ca[2] = &sum_ab * &teta_sq_plus_denom_sq;
        cb[2] = ExtendedInt::one();
        ca[3] = if segment_index == SiteIndex::Two {
            -teta
        } else {
            teta
        };
        cb[3] = det;
        let segm_len = ef::ExtendedExponentFpt::from(segm_len).sqrt();
        tln!(" ca[0]:{:?}", ca[0]);
        tln!(" ca[1]:{:?}", ca[1]);
        tln!(" ca[2]:{:?}", ca[2]);
        tln!(" ca[3]:{:?}", ca[3]);
        tln!(" cb[0]:{:?}", cb[0]);
        tln!(" cb[1]:{:?}", cb[1]);
        tln!(" cb[2]:{:?}", cb[2]);
        tln!(" cb[3]:{:?}", cb[3]);
        tln!(" segm_len:{:.12}", segm_len.d());

        let eval4 = rf::eval4(&ca, &cb);
        tln!("eval4:{:.12}", eval4.d());

        c_event.set_lower_x_xf(eval4 * inv_denom_sqr * 0.5f64 / segm_len);
    }
    #[cfg(feature = "console_debug")]
    {
        tln!(
            "<-pps(x:{:.12}, y:{:.12}, lx:{:.12})",
            c_event.x(),
            c_event.y(),
            c_event.lower_x()
        );
    }
}

/// Recompute parameters of the point, segment, segment circle event using high-precision library.
#[allow(non_snake_case)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn pss<I: InputType>(
    point1: Point<I>,
    site2: &vse::SiteEvent<I>,
    site3: &vse::SiteEvent<I>,
    point_index: SiteIndex,
    c_event: &mut CircleEvent,
    recompute_c_x: bool,
    recompute_c_y: bool,
    recompute_lower_x: bool,
) {
    pss::pss_impl(
        point1,
        site2,
        site3,
        point_index,
        c_event,
        Recompute {
            c_x: recompute_c_x,
            c_y: recompute_c_y,
            lower_x: recompute_lower_x,
        },
    );
}
