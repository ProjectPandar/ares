//! Packed outline sizes and the compacted prime tower keep-out clearance
//! (`Arrange.cpp:160-206,334-347`).

use super::{ArrangeParams, ArrangePolygon, Coord, MAX_OUTER_NOZZLE_DIAMETER, Point, Polygon};
use crate::geometry::{BoundingBox, JoinType, offset_expolygon};

/// `EPSILON` (`libslic3r.h:52`).
const EPSILON: f64 = 1e-4;

/// `Arrange.cpp:160-178`: the packed outline size of an item at a rotation.
pub(super) fn packed_size(item: &ArrangePolygon, inflation: Coord, rotation: f64) -> [Coord; 2] {
    let outline = if inflation > 0 {
        offset_expolygon(&item.poly, inflation as f32, JoinType::Square, 3.0)
            .expect("offset of an arrangement shape")
            .first()
            .map(|shape| shape.contour().clone())
    } else {
        None
    };
    let mut outline = outline.unwrap_or_else(|| item.poly.contour().clone());
    let (sin, cos) = rotation.sin_cos();
    outline.rotate(cos, sin);
    let Some(bounds) = BoundingBox::from_polygon(&outline) else {
        return [0, 0];
    };
    [
        bounds.max().x() - bounds.min().x(),
        bounds.max().y() - bounds.min().y(),
    ]
}

#[derive(Clone, Copy)]
pub(super) struct ItemSizes {
    pub(super) inflation: Coord,
    pub(super) rotation: f64,
    pub(super) bare: [Coord; 2],
    pub(super) inflated: [Coord; 2],
}

/// `Arrange.cpp:183-198`: lowers the inflation so the packed item fits `room`.
pub(super) fn cap_to_room(
    item: &mut ArrangePolygon,
    sizes: ItemSizes,
    room: [Coord; 2],
) -> [Coord; 2] {
    let mut size = sizes.inflated;
    for _ in 0..2 {
        if item.inflation <= 0 || (size[0] <= room[0] && size[1] <= room[1]) {
            break;
        }
        let mut ratio = 1.0_f64;
        for axis in 0..2 {
            if size[axis] <= room[axis] {
                continue;
            }
            let span = size[axis] - sizes.bare[axis];
            ratio = ratio.min((room[axis] - sizes.bare[axis]) as f64 / span as f64);
        }
        item.inflation = (item.inflation as f64 * ratio.max(0.0)) as Coord;
        size = packed_size(item, item.inflation, sizes.rotation);
    }
    size
}

/// `Arrange.cpp:201-206`: whether the bed fills its bounding box.
pub(super) fn is_box_bed(bed: &[Point]) -> bool {
    let Some(bounds) = BoundingBox::from_points(bed.iter().copied()) else {
        return false;
    };
    let [width, height] = bounds.size();
    let bb_area = width * height;
    bb_area > 0.0 && 1.0 - Polygon::new(bed.to_vec()).area().abs() / bb_area < 1e-3
}

/// `compacted_tower_arrange_clearance` (`Arrange.cpp:334-347`): how far in mm placed objects
/// stay from a compacted prime tower.
pub fn compacted_tower_arrange_clearance(
    placed: &[ArrangePolygon],
    params: &ArrangeParams,
    toolhead_radius: f64,
) -> f64 {
    let all_short = !placed.is_empty()
        && placed
            .iter()
            .all(|item| item.height <= f64::from(params.nozzle_height) + EPSILON);
    if all_short {
        MAX_OUTER_NOZZLE_DIAMETER
    } else {
        toolhead_radius
    }
}
