//! Fast spatial pre-filter for `previous_curled` influence boxes
//! (`ExtrusionProcessor.hpp:381-395`) using a 64-bit `8x8` occupancy grid
//! plus exact integer influence-box test so separated curled corners on a
//! layer do not force interior perimeters onto the slow path.

use super::sections::scale_trunc;
use super::{CurledLine, EstimateRequest, ExtendedPoint};
use crate::geometry::CoordinateScale;

#[derive(Clone, Copy)]
pub(super) struct CurledFilter<'a> {
    pub(super) lines: &'a [CurledLine],
    radius: i64,
    bounds: [i64; 4],
    cell_w: i64,
    cell_h: i64,
    grid_mask: u64,
}

impl<'a> CurledFilter<'a> {
    pub(super) fn new(request: &EstimateRequest<'a>) -> Option<Self> {
        if !request.options.slowdown_for_curled_perimeters
            || request.geometry.previous_curled.is_empty()
        {
            return None;
        }
        let lines = request.geometry.previous_curled;
        let radius = scale_trunc(
            10.0 * f64::from(request.properties.width),
            request.geometry.scale,
        );
        let mut raw = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
        for line in lines {
            let [[x0, y0], [x1, y1]] = line.endpoints();
            raw[0] = raw[0].min(x0.min(x1));
            raw[1] = raw[1].min(y0.min(y1));
            raw[2] = raw[2].max(x0.max(x1));
            raw[3] = raw[3].max(y0.max(y1));
        }
        let bounds = [
            raw[0] - radius,
            raw[1] - radius,
            raw[2] + radius,
            raw[3] + radius,
        ];
        let cell_w = ((bounds[2] - bounds[0]).max(0) / 8) + 1;
        let cell_h = ((bounds[3] - bounds[1]).max(0) / 8) + 1;
        let mut grid_mask = 0_u64;
        for line in lines {
            let [[x0, y0], [x1, y1]] = line.endpoints();
            let lx0 = ((x0.min(x1) - radius - bounds[0]) / cell_w).clamp(0, 7) as u32;
            let lx1 = ((x0.max(x1) + radius - bounds[0]) / cell_w).clamp(0, 7) as u32;
            let ly0 = ((y0.min(y1) - radius - bounds[1]) / cell_h).clamp(0, 7) as u32;
            let ly1 = ((y0.max(y1) + radius - bounds[1]) / cell_h).clamp(0, 7) as u32;
            let row_bits = (((1_u16 << (lx1 - lx0 + 1)) - 1) as u64) << lx0;
            for cy in ly0..=ly1 {
                grid_mask |= row_bits << (cy * 8);
            }
        }
        Some(Self {
            lines,
            radius,
            bounds,
            cell_w,
            cell_h,
            grid_mask,
        })
    }

    #[inline]
    pub(super) fn midpoint_near_any(
        &self,
        a: (f64, f64),
        b: (f64, f64),
        scale: CoordinateScale,
    ) -> bool {
        let mx = scale_trunc((a.0 + b.0) * 0.5, scale);
        let my = scale_trunc((a.1 + b.1) * 0.5, scale);
        if mx < self.bounds[0] || mx > self.bounds[2] || my < self.bounds[1] || my > self.bounds[3]
        {
            return false;
        }
        let cx = ((mx - self.bounds[0]) / self.cell_w) as u32;
        let cy = ((my - self.bounds[1]) / self.cell_h) as u32;
        if (self.grid_mask >> (cy * 8 + cx)) & 1 == 0 {
            return false;
        }
        let (min_qx, max_qx) = (mx - self.radius, mx + self.radius);
        let (min_qy, max_qy) = (my - self.radius, my + self.radius);
        self.lines.iter().any(|line| {
            let [[x0, y0], [x1, y1]] = line.endpoints();
            x0.max(x1) >= min_qx
                && x0.min(x1) <= max_qx
                && y0.max(y1) >= min_qy
                && y0.min(y1) <= max_qy
        })
    }

    pub(super) fn points_free(&self, points: &[(f64, f64)], scale: CoordinateScale) -> bool {
        let last = *points.last().unwrap();
        !self.midpoint_near_any(last, last, scale)
            && !points
                .windows(2)
                .any(|pair| self.midpoint_near_any(pair[0], pair[1], scale))
    }

    pub(super) fn extended_free(&self, points: &[ExtendedPoint], scale: CoordinateScale) -> bool {
        let last = *points.last().unwrap();
        !self.midpoint_near_any((last.x, last.y), (last.x, last.y), scale)
            && !points.windows(2).any(|pair| {
                self.midpoint_near_any((pair[0].x, pair[0].y), (pair[1].x, pair[1].y), scale)
            })
    }
}
