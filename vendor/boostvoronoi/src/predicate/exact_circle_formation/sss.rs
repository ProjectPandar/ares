// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_predicates.hpp header file

//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)

use super::coord_diff;
use crate::circle_event::CircleEvent;
use crate::extended_scalar::extended_int::ExtendedInt;
use crate::extended_scalar::robust_sqrt_expr as rf;
use crate::site_event as vse;
use crate::{InputType, tln};
use num_traits::{One, Zero};

/// Recompute parameters of the segment, segment, segment circle event using high-precision library.
pub(crate) fn sss<I: InputType>(
    site1: &vse::SiteEvent<I>,
    site2: &vse::SiteEvent<I>,
    site3: &vse::SiteEvent<I>,
    c_event: &mut CircleEvent,
    recompute_c_x: bool,
    recompute_c_y: bool,
    recompute_lower_x: bool,
) {
    tln!(
        ">ExactCircleFormationFunctor:sss site1:{:?} site2:{:?}, site3:{:?}, recompute_c_x:{} recompute_c_y:{}, recompute_lower_x:{}",
        site1,
        site2,
        site3,
        recompute_c_x,
        recompute_c_y,
        recompute_lower_x
    );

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

    // c_a - corresponds to the cross product.
    // c_b - corresponds to the squared length.

    let seg_a = [
        coord_diff(site1.x1(), site1.x0()),
        coord_diff(site2.x1(), site2.x0()),
        coord_diff(site3.x1(), site3.x0()),
    ];
    let seg_b = [
        coord_diff(site1.y1(), site1.y0()),
        coord_diff(site2.y1(), site2.y0()),
        coord_diff(site3.y1(), site3.y0()),
    ];

    let seg_c = [
        ExtendedInt::from(site1.x0()) * ExtendedInt::from(site1.y1())
            - ExtendedInt::from(site1.y0()) * ExtendedInt::from(site1.x1()),
        ExtendedInt::from(site2.x0()) * ExtendedInt::from(site2.y1())
            - ExtendedInt::from(site2.y0()) * ExtendedInt::from(site2.x1()),
        ExtendedInt::from(site3.x0()) * ExtendedInt::from(site3.y1())
            - ExtendedInt::from(site3.y0()) * ExtendedInt::from(site3.x1()),
    ];

    for (i, aa) in seg_a.iter().enumerate().take(3) {
        c_b[i] = aa * aa + &seg_b[i] * &seg_b[i];
    }
    for (i, c_a_i) in c_a.iter_mut().enumerate().take(3) {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        *c_a_i = &seg_a[j] * &seg_b[k] - &seg_a[k] * &seg_b[j];
    }
    let denom = rf::eval3(&c_a, &c_b);

    if recompute_c_y {
        for (i, c_a_i) in c_a.iter_mut().enumerate().take(3) {
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            *c_a_i = &seg_b[j] * &seg_c[k] - &seg_b[k] * &seg_c[j];
        }
        let c_y = rf::eval3(&c_a, &c_b);
        c_event.set_y_xf(c_y / denom);
    }

    if recompute_c_x || recompute_lower_x {
        c_a[3] = ExtendedInt::zero();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            c_a[i] = &seg_a[j] * &seg_c[k] - &seg_a[k] * &seg_c[j];
            if recompute_lower_x {
                c_a[3] = &c_a[3] + &(&c_a[i] * &seg_b[i]);
            }
        }

        if recompute_c_x {
            let c_x = rf::eval3(&c_a, &c_b);
            c_event.set_x_xf(c_x / denom);
        }

        if recompute_lower_x {
            c_b[3] = ExtendedInt::one();
            let lower_x = rf::eval4(&c_a, &c_b);
            c_event.set_lower_x_xf(lower_x / denom);
        }
    }
    #[cfg(feature = "console_debug")]
    {
        tln!(
            "sss(x:{:.12}, y:{:.12}, lx:{:.12})",
            c_event.x(),
            c_event.y(),
            c_event.lower_x()
        );
    }
}
