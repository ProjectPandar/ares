//! Exact per-extruder unprintable-area masks (`GCodeProcessor.cpp:3023-3032`).

use super::{polygon, scale, translated};
use crate::geometry::{
    BoundingBox, Point, Polygon, difference_polygons_paths, intersection_polygons_paths,
};
use crate::{Point2d, SliceError};

pub(super) struct UnprintableAreas {
    areas: Vec<Vec<Polygon>>,
    bboxes: Vec<Option<BoundingBox>>,
}

impl UnprintableAreas {
    pub(super) fn new(
        plate: &Polygon,
        extruder_areas: &[Vec<Point2d>],
    ) -> Result<Self, SliceError> {
        let mut areas = Vec::with_capacity(extruder_areas.len());
        let mut bboxes = Vec::with_capacity(extruder_areas.len());
        for points in extruder_areas {
            let paths = difference_polygons_paths(std::slice::from_ref(plate), &[polygon(points)])
                .map_err(|error| {
                    SliceError::InvalidInput(format!(
                        "extruder printable-area difference failed: {error:?}"
                    ))
                })?;
            bboxes.push(BoundingBox::from_polygons(&paths));
            areas.push(paths);
        }
        Ok(Self { areas, bboxes })
    }

    pub(super) fn mask(&self, bounds: BoundingBox, offset: Point) -> Result<u64, SliceError> {
        let bbox = translated(
            bounds.inflated(scale(0.0001)),
            Point::new(-offset.x(), -offset.y()),
        );
        let bbox_polygon = bbox_polygon(bbox);
        let mut mask = 0u64;
        for (index, (areas, area_bounds)) in self.areas.iter().zip(&self.bboxes).enumerate() {
            if index >= 64 {
                break;
            }
            let Some(area_bounds) = area_bounds else {
                continue;
            };
            if areas.is_empty() || !area_bounds.overlap(bbox) {
                continue;
            }
            let hit = intersection_polygons_paths(areas, std::slice::from_ref(&bbox_polygon))
                .map_err(|error| {
                    SliceError::InvalidInput(format!(
                        "extruder printable-area intersection failed: {error:?}"
                    ))
                })?;
            if !hit.is_empty() {
                mask |= 1u64 << index;
            }
        }
        Ok(mask)
    }

    pub(super) fn len(&self) -> usize {
        self.areas.len()
    }
}

fn bbox_polygon(bounds: BoundingBox) -> Polygon {
    Polygon::new(vec![
        bounds.min(),
        Point::new(bounds.max().x(), bounds.min().y()),
        bounds.max(),
        Point::new(bounds.min().x(), bounds.max().y()),
    ])
}
