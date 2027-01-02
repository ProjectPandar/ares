//! The area every nozzle reaches (`PartPlate::get_build_volume`, `get_shared_printable_polygon`,
//! `PartPlate.cpp:5293-5318`).

use super::{BoundingBox, PlateList};
use crate::Point2d;
use crate::geometry::{Point, Polygon};
use crate::plater::arrange_job::shared_poly;
use crate::project::plate_bounds::SCENE_EPSILON;

impl PlateList {
    /// `PartPlate::get_build_volume(true)` (`PartPlate.cpp:5293-5314`) of the plate at `index`:
    /// the box of the nozzle areas' shared polygon, else the plate box.
    pub(in crate::plater) fn shared_build_volume(
        &self,
        index: usize,
        extruder_areas: &[Vec<Point2d>],
        bed: &[Point2d],
    ) -> BoundingBox {
        let origin = self.plates[index].origin;
        let Some(shared) = shared_area(origin, extruder_areas, bed) else {
            return self.plate_box(origin);
        };
        let unscale = |value: i64| value as f64 * crate::arrangement::SCALING_FACTOR;
        let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
        for point in shared.points() {
            for (axis, value) in [point.x(), point.y()].into_iter().enumerate() {
                min[axis] = min[axis].min(unscale(value));
                max[axis] = max[axis].max(unscale(value));
            }
        }
        (
            [
                min[0] - SCENE_EPSILON,
                min[1] - SCENE_EPSILON,
                -SCENE_EPSILON,
            ],
            [
                max[0] + SCENE_EPSILON,
                max[1] + SCENE_EPSILON,
                f64::from(self.height) + SCENE_EPSILON,
            ],
        )
    }

    /// Where a dragged prime tower may stand (`Selection.cpp:1300-1303`): the nozzle areas'
    /// shared polygon, else the plate's shape.
    pub(super) fn tower_area(
        &self,
        index: usize,
        extruder_areas: &[Vec<Point2d>],
        bed: &[Point2d],
    ) -> Polygon {
        let origin = self.plates[index].origin;
        shared_area(origin, extruder_areas, bed).unwrap_or_else(|| {
            let scaled = |point: Point2d| {
                Point::new(
                    super::wipe_tower::scaled(point.x),
                    super::wipe_tower::scaled(point.y),
                )
            };
            Polygon::new(moved(bed, origin).into_iter().map(scaled).collect())
        })
    }
}

/// `get_shared_poly` of the nozzle areas at the plate's origin (`set_shape`,
/// `PartPlate.cpp:5150-5173`); `None` without areas or where they share nothing.
fn shared_area(
    origin: [f64; 2],
    extruder_areas: &[Vec<Point2d>],
    bed: &[Point2d],
) -> Option<Polygon> {
    if extruder_areas.is_empty() {
        return None;
    }
    let areas: Vec<_> = extruder_areas
        .iter()
        .map(|area| moved(area, origin))
        .collect();
    let shared = shared_poly(&areas, &moved(bed, origin));
    (!shared.is_empty()).then(|| Polygon::new(shared))
}

fn moved(area: &[Point2d], origin: [f64; 2]) -> Vec<Point2d> {
    area.iter()
        .map(|point| Point2d {
            x: point.x + origin[0],
            y: point.y + origin[1],
        })
        .collect()
}
