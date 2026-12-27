// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_predicates.hpp header file

//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)

use super::{Recompute, coord_diff, coord_double, coord_sum, coord_sum_minus_double};
use crate::circle_event::CircleEvent;
use crate::extended_scalar::extended_exp_fpt as ef;
use crate::extended_scalar::extended_int::ExtendedInt;
use crate::extended_scalar::robust_sqrt_expr as rf;
use crate::geometry::Point;
use crate::predicate::SiteIndex;
use crate::site_event as vse;
use crate::{InputType, tln};
use num_traits::{One, Zero};

/// Recompute parameters of the point, segment, segment circle event using high-precision library.
pub(super) fn pss_impl<I: InputType>(
    point1: Point<I>,
    site2: &vse::SiteEvent<I>,
    site3: &vse::SiteEvent<I>,
    point_index: SiteIndex,
    c_event: &mut CircleEvent,
    recompute: Recompute,
) {
    let mut c: [ExtendedInt; 2] = [ExtendedInt::zero(), ExtendedInt::zero()];
    let mut c_a: [ExtendedInt; 4] = [
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
    ];
    let mut c_b: [ExtendedInt; 4] = [
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
        ExtendedInt::zero(),
    ];

    let segm_start1 = site2.point1();
    let segm_end1 = site2.point0();
    let segm_start2 = site3.point0();
    let segm_end2 = site3.point1();
    let a: [ExtendedInt; 2] = [
        coord_diff(segm_end1.x, segm_start1.x),
        coord_diff(segm_end2.x, segm_start2.x),
    ];

    let b: [ExtendedInt; 2] = [
        coord_diff(segm_end1.y, segm_start1.y),
        coord_diff(segm_end2.y, segm_start2.y),
    ];
    tln!("->ExactCircleFormationFunctor:pss");
    tln!(" a[0]={:?}", a[0]);
    tln!(" a[1]={:?}", a[1]);
    tln!(" b[0]={:?}", b[0]);
    tln!(" b[1]={:?}", b[1]);
    tln!(" recompute_c_x:{}", recompute.c_x);
    tln!(" recompute_c_y:{}", recompute.c_y);
    tln!(" recompute_lower_x:{}", recompute.lower_x);

    let orientation: ExtendedInt = &a[1] * &b[0] - &a[0] * &b[1];
    tln!(" orientation={:?}", orientation);

    if orientation.is_zero() {
        let a0_sq = &a[0] * &a[0];
        let b0_sq = &b[0] * &b[0];
        let a0_b0 = &a[0] * &b[0];
        let segm_len0 = &a0_sq + &b0_sq;
        let denom = ef::ExtendedExponentFpt::from(segm_len0.shl1_signed(false));

        c[0] = coord_diff(segm_start2.x, segm_start1.x) * &b[0]
            - coord_diff(segm_start2.y, segm_start1.y) * &a[0];
        let dx: ExtendedInt = coord_diff(point1.y, segm_start1.y) * &a[0]
            - coord_diff(point1.x, segm_start1.x) * &b[0];
        let dy: ExtendedInt = coord_diff(point1.x, segm_start2.x) * &b[0]
            - coord_diff(point1.y, segm_start2.y) * &a[0];
        c_b[0] = &dx * &dy;
        c_b[1] = ExtendedInt::one();

        if recompute.c_y {
            c_a[0] = b[0].shl1_signed(point_index != SiteIndex::Two);
            tln!(" cA[0]={:?}", c_a[0]);
            tln!(" a[0]={:?}", a[0]);
            tln!(" b[0]={:?}", b[0]);
            tln!(
                " segm_start1.x={:?} segm_start1.y={:?}",
                segm_start1.x,
                segm_start1.y
            );
            tln!(
                " segm_start2.x={:?} segm_start2.y={:?}",
                segm_start2.x,
                segm_start2.y
            );
            c_a[1] = coord_sum(segm_start1.y, segm_start2.y) * &a0_sq
                - coord_sum_minus_double(segm_start1.x, segm_start2.x, point1.x) * &a0_b0
                + coord_double(point1.y) * &b0_sq;
            tln!("cA[1]={:?}", c_a[1]);
            let c_y = rf::eval2(&c_a, &c_b);
            tln!("c_y={:?}", c_y);
            tln!("denom={:?}", denom);
            c_event.set_y_xf(c_y / denom);
        }

        if recompute.c_x || recompute.lower_x {
            c_a[0] = a[0].shl1_signed(point_index != SiteIndex::Two);
            c_a[1] = coord_sum(segm_start1.x, segm_start2.x) * &b0_sq
                - coord_sum_minus_double(segm_start1.y, segm_start2.y, point1.y) * &a0_b0
                + coord_double(point1.x) * &a0_sq;
            tln!(" cA[0]={:.0}", c_a[0].d());
            tln!(" cA[1]={:.0}", c_a[1].d());

            if recompute.c_x {
                let c_x = rf::eval2(&c_a, &c_b);
                tln!(" c_x={:.0}", c_x.d());
                tln!(" denom={:.0}", denom.d());
                tln!(" c_x/denom={:.0}", (c_x / denom).d());

                c_event.set_x_xf(c_x / denom);
            }

            if recompute.lower_x {
                c_a[2] = if c[0].is_neg() {
                    -c[0].clone()
                } else {
                    c[0].clone()
                };
                c_b[2] = segm_len0.clone();
                let lower_x = rf::eval3(&c_a, &c_b);
                c_event.set_lower_x_xf(lower_x / denom);
            }
        }
        return;
    }
    c[0] = ExtendedInt::from(segm_end1.x) * &b[0] - ExtendedInt::from(segm_end1.y) * &a[0];
    c[1] = ExtendedInt::from(segm_end2.y) * &a[1] - ExtendedInt::from(segm_end2.x) * &b[1];
    let ix: ExtendedInt = &a[0] * &c[1] + &a[1] * &c[0];
    let iy: ExtendedInt = &b[0] * &c[1] + &b[1] * &c[0];
    let px_orientation = ExtendedInt::from(point1.x) * &orientation;
    let py_orientation = ExtendedInt::from(point1.y) * &orientation;
    let dx = &ix - &px_orientation;
    let dy = &iy - &py_orientation;
    tln!(" ix={:?}", ix);
    tln!(" iy={:?}", iy);
    tln!(" dx={:?}", dx);
    tln!(" dy={:?}", dy);

    if dx.is_zero() && dy.is_zero() {
        let denom = ef::ExtendedExponentFpt::from(&orientation);
        let c_x = ef::ExtendedExponentFpt::from(&ix) / denom;
        let c_y = ef::ExtendedExponentFpt::from(&iy) / denom;
        c_event.set_3_ext(c_x, c_y, c_x);
        return;
    }

    let sign = ExtendedInt::from(
        if point_index == SiteIndex::Two { 1 } else { -1 }
            * if orientation.is_neg() { 1 } else { -1 },
    );
    tln!(" a[1]={:?}", &a[1]);
    tln!(" b[1]={:?}", &b[1]);
    tln!(" cA[0]={:?}", -(&a[1] * &dx));
    tln!(" cA[1]={:?}", -(&b[1] * &dy));

    let dot_a1 = &dx * &a[1] + &dy * &b[1];
    let dot_a0 = &dx * &a[0] + &dy * &b[0];
    let d_sq = &dx * &dx + &dy * &dy;
    c_a[0] = -dot_a1.clone();
    c_a[1] = -dot_a0.clone();
    c_a[2] = sign.clone();
    c_a[3] = ExtendedInt::zero();

    tln!(" cA[0]={:?}", c_a[0]);
    tln!(" cA[1]={:?}", c_a[1]);
    tln!(" cA[2]={:?}", c_a[2]);
    tln!(" cA[3]={:?}", c_a[3]);

    c_b[0] = &a[0] * &a[0] + &b[0] * &b[0];
    c_b[1] = &a[1] * &a[1] + &b[1] * &b[1];
    c_b[2] = &a[0] * &a[1] + &b[0] * &b[1];
    let cross0 = &a[0] * &dy - &b[0] * &dx;
    let cross1 = &a[1] * &dy - &b[1] * &dx;
    c_b[3] = (&cross0 * &cross1).shl1_signed(true);
    let temp = rf::sqrt_expr_evaluator_pss4(&c_a[0..], &c_b[0..]);
    let denom = temp * ef::ExtendedExponentFpt::from(&orientation);

    if recompute.c_y {
        c_a[0] = &d_sq * &b[1] - &dot_a1 * &iy;
        c_a[1] = &d_sq * &b[0] - &dot_a0 * &iy;
        c_a[2] = &iy * &sign;
        let cy = rf::sqrt_expr_evaluator_pss4(&c_a[0..], &c_b[0..]);
        c_event.set_y_xf(cy / denom);
    }

    if recompute.c_x || recompute.lower_x {
        c_a[0] = &d_sq * &a[1] - &dot_a1 * &ix;
        c_a[1] = &d_sq * &a[0] - &dot_a0 * &ix;
        c_a[2] = &ix * &sign;

        if recompute.c_x {
            let cx = rf::sqrt_expr_evaluator_pss4(&c_a, &c_b);
            c_event.set_x_xf(cx / denom);
        }

        if recompute.lower_x {
            let oriented = &orientation * &d_sq;
            c_a[3] = if temp.is_neg() { -oriented } else { oriented };
            let lower_x = rf::sqrt_expr_evaluator_pss4(&c_a, &c_b);
            c_event.set_lower_x_xf(lower_x / denom);
        }
    }
    #[cfg(feature = "console_debug")]
    {
        tln!(
            "pss(x:{:.12}, y:{:.12}, lx:{:.12})",
            c_event.x(),
            c_event.y(),
            c_event.lower_x()
        );
        tln!(
            "recompute_c_x:{}, recompute_c_y:{}, recompute_lower_x:{}",
            recompute.c_x,
            recompute.c_y,
            recompute.lower_x
        );
    }
}
