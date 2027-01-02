//! Dragging the prime tower: the wipe tower branch of `Selection::translate`
//! (`Selection.cpp:1297-1324`).

use super::PlateList;
use super::tower_default::move_box_inside_polygon;
use super::wipe_tower::{WIPE_TOWER_MARGIN, scaled, scaled_f32};
use crate::Point2d;
use crate::geometry::Point;

impl PlateList {
    /// The position nearest to `position` that keeps `bounds` a margin inside the area every
    /// nozzle of the plate reaches.
    pub(in crate::plater) fn clamp_tower(
        &self,
        index: usize,
        (extruder_areas, bed): (&[Vec<Point2d>], &[Point2d]),
        [min, max]: [[f64; 2]; 2],
        position: [f64; 2],
    ) -> [f64; 2] {
        let corner = |corner: [f64; 2]| {
            let scaled = |axis: usize| scaled_f32((corner[axis] + position[axis]) as f32);
            Point::new(scaled(0), scaled(1))
        };
        let shift = move_box_inside_polygon(
            (corner(min), corner(max)),
            &self.tower_area(index, extruder_areas, bed),
            scaled(WIPE_TOWER_MARGIN),
        );
        std::array::from_fn(|axis| position[axis] + f64::from(shift[axis]))
    }
}
