//! `BuildVolume` extruder printable areas (`BuildVolume.cpp:94-173,444-531`):
//! the per-nozzle area and height volume state used by the extruder placement
//! notices. The bed volume itself stays in `print_volume.rs`.

use super::bounds::{extents, transformed_hull_bounds};
use super::circle::fit_circle;
use super::convex::{convex_hull, is_convex_polygon, is_scaled_rectangle, point_in_convex};
use super::{BedShape, ObjectState, PrintVolume, SCENE_EPSILON};
use crate::Nullable;
use crate::{Point2d, Point3d, ProjectSettings, ProjectVolume, Transform3d};

pub(super) struct ExtruderVolume {
    shape: BedShape,
    min: [f64; 2],
    max: [f64; 2],
    max_z: f64,
    same_with_bed: bool,
}

fn classify(area: &[Point2d]) -> BedShape {
    let (min, max) = extents(area);
    if is_scaled_rectangle(area) {
        BedShape::Rectangle { min, max }
    } else if area.len() < 3 {
        BedShape::Invalid
    } else if let Some(circle) = fit_circle(area) {
        BedShape::Circle(circle)
    } else {
        let hull = convex_hull(area);
        if is_convex_polygon(area, &hull) {
            BedShape::Convex { hull }
        } else {
            BedShape::Custom { hull }
        }
    }
}

/// `BuildVolume::BuildVolume` extruder volume construction, translated to the
/// selected plate's grid origin.
pub(super) fn extruder_volumes(
    settings: &ProjectSettings,
    origin: (f64, f64),
    bed_area: &[Point2d],
    bed_max_z: f64,
) -> Vec<ExtruderVolume> {
    let remaining = &settings.printer.remaining;
    let printable_height = remaining.printable_height.0;
    remaining
        .extruder_printable_area
        .0
        .iter()
        .enumerate()
        .filter_map(|(index, area)| {
            if area.is_empty() {
                return None;
            }
            let translated: Vec<Point2d> = area
                .iter()
                .map(|point| Point2d::new(point.x + origin.0, point.y + origin.1))
                .collect();
            let height = match remaining.extruder_printable_height.0.get(index) {
                Some(Nullable::Value(value)) => value.0,
                _ => printable_height,
            };
            let (min, max) = extents(&translated);
            let same_with_bed = height == printable_height
                && translated.len() == bed_area.len()
                && translated
                    .iter()
                    .zip(bed_area)
                    .all(|(left, right)| left.x == right.x && left.y == right.y);
            Some(ExtruderVolume {
                shape: classify(&translated),
                min,
                max,
                max_z: if same_with_bed { bed_max_z } else { height },
                same_with_bed,
            })
        })
        .collect()
}

impl PrintVolume {
    /// `BuildVolume::volume_state_bbox` / `BuildVolume::object_state`: the
    /// transformed ModelPart volume's state in this print volume.
    pub(crate) fn volume_state(&self, volume: &ProjectVolume, matrix: Transform3d) -> ObjectState {
        let (min, max) = match volume.mesh().convex_hull_3d() {
            Some(hull) => transformed_hull_bounds(hull, matrix),
            None => {
                let vertices: Vec<Point3d> = volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|vertex| matrix.transform_point(*vertex))
                    .collect();
                bounds_of(&vertices)
            }
        };
        self.hull_state(min, max, || {
            volume
                .mesh()
                .vertices()
                .iter()
                .map(|vertex| matrix.transform_point(*vertex))
                .collect()
        })
    }

    /// The `inside_extruders` vector of
    /// `BuildVolume::check_volume_bbox_state_with_extruder_areas` (rectangle
    /// bed) or `check_object_state_with_extruder_areas` (other beds).
    /// Returns `None` when the printer has no extruder areas.
    pub(crate) fn extruder_inside(
        &self,
        volume: &ProjectVolume,
        matrix: Transform3d,
    ) -> Option<Vec<bool>> {
        if self.extruders.is_empty() {
            return None;
        }
        let vertices: Vec<Point3d> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|vertex| matrix.transform_point(*vertex))
            .collect();
        let bounds = bounds_of(&vertices);
        let rectangle_bed = matches!(self.shape, BedShape::Rectangle { .. });
        Some(
            self.extruders
                .iter()
                .map(|extruder| {
                    extruder_contains(extruder, rectangle_bed, self.max_z, bounds, &vertices)
                })
                .collect(),
        )
    }
}

fn extruder_contains(
    extruder: &ExtruderVolume,
    rectangle_bed: bool,
    bed_max_z: f64,
    (min, max): ([f64; 3], [f64; 3]),
    vertices: &[Point3d],
) -> bool {
    if extruder.same_with_bed {
        return true;
    }
    if rectangle_bed {
        let eps = SCENE_EPSILON;
        return min[0] >= extruder.min[0] - eps
            && min[1] >= extruder.min[1] - eps
            && max[0] <= extruder.max[0] + eps
            && max[1] <= extruder.max[1] + eps
            && max[2] <= extruder.max_z + eps;
    }
    match &extruder.shape {
        BedShape::Rectangle { min, max } => {
            let eps = SCENE_EPSILON;
            vertices.iter().all(|vertex| {
                vertex.x >= min[0] - eps
                    && vertex.y >= min[1] - eps
                    && vertex.x <= max[0] + eps
                    && vertex.y <= max[1] + eps
                    && vertex.z <= extruder.max_z + eps
                    && vertex.z >= -eps
            })
        }
        BedShape::Circle(circle) => circle_contains(circle, bed_max_z, vertices),
        BedShape::Convex { hull } | BedShape::Custom { hull } => vertices
            .iter()
            .all(|vertex| point_in_convex(hull, [vertex.x, vertex.y])),
        BedShape::Invalid => true,
    }
}

fn circle_contains(circle: &super::Circle, bed_max_z: f64, vertices: &[Point3d]) -> bool {
    let radius = circle.radius + SCENE_EPSILON;
    vertices.iter().all(|vertex| {
        let dx = vertex.x - circle.center[0];
        let dy = vertex.y - circle.center[1];
        dx * dx + dy * dy <= radius * radius && vertex.z < bed_max_z + SCENE_EPSILON
    })
}
fn bounds_of(vertices: &[Point3d]) -> ([f64; 3], [f64; 3]) {
    vertices.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(mut min, mut max), point| {
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
            (min, max)
        },
    )
}
