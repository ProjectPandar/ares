//! `BuildVolume` extruder printable areas (`BuildVolume.cpp:94-173,444-531`):
//! the per-nozzle area and height volume state used by the extruder placement
//! notices. The bed volume itself stays in `print_volume.rs`.

use super::bounds::{extents, placement_bounds};
use super::circle::fit_circle;
use super::convex::is_scaled_rectangle;
use super::{BedShape, Circle, ObjectState, PrintVolume, SCENE_EPSILON};
use crate::Nullable;
use crate::{Point2d, Point3d, ProjectSettings, ProjectVolume, Transform3d};

pub(super) enum ExtruderShape {
    Rectangle { min: [f64; 2], max: [f64; 2] },
    Circle(Circle),
    Invalid,
}

pub(super) struct ExtruderVolume {
    shape: ExtruderShape,
    min: [f64; 2],
    max: [f64; 2],
    height: f64,
    same_with_bed: bool,
}

fn classify(area: &[Point2d]) -> ExtruderShape {
    let (min, max) = extents(area);
    if is_scaled_rectangle(area) {
        ExtruderShape::Rectangle { min, max }
    } else if area.len() > 3
        && let Some(circle) = fit_circle(area)
    {
        ExtruderShape::Circle(circle)
    } else {
        ExtruderShape::Invalid
    }
}

/// `BuildVolume::BuildVolume` extruder volume construction, translated to the
/// selected plate's grid origin.
pub(super) fn extruder_volumes(
    settings: &ProjectSettings,
    origin: (f64, f64),
    bed_area: &[Point2d],
    bed_shape: &BedShape,
) -> Vec<ExtruderVolume> {
    let remaining = &settings.printer.remaining;
    let printable_height = remaining.printable_height.0;
    if remaining
        .extruder_printable_area
        .0
        .iter()
        .any(Vec::is_empty)
    {
        return Vec::new();
    }
    remaining
        .extruder_printable_area
        .0
        .iter()
        .enumerate()
        .map(|(index, area)| {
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
            ExtruderVolume {
                shape: if matches!(bed_shape, BedShape::Invalid) {
                    ExtruderShape::Invalid
                } else {
                    classify(&translated)
                },
                min,
                max,
                height,
                same_with_bed,
            }
        })
        .collect()
}

impl PrintVolume {
    /// The `BuildVolume::volume_state_bbox` / `object_state` placement state,
    /// including `Below` and the sinking volume's above-bed bounds.
    pub(crate) fn volume_state(&self, volume: &ProjectVolume, matrix: Transform3d) -> ObjectState {
        let (min, max, _) = placement_bounds(volume, matrix);
        if max[2] < 0.0 {
            return ObjectState::Below;
        }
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
        let (min, max, sinking) = placement_bounds(volume, matrix);
        let rectangle_bed = matches!(self.shape, BedShape::Rectangle { .. });
        let vertices: Vec<Point3d> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|vertex| matrix.transform_point(*vertex))
            .collect();
        let vertices: Vec<Point3d> = if sinking && !rectangle_bed {
            vertices
                .into_iter()
                .filter(|vertex| vertex.z >= -SCENE_EPSILON)
                .collect()
        } else {
            vertices
        };
        Some(
            self.extruders
                .iter()
                .map(|extruder| {
                    extruder_contains(extruder, rectangle_bed, self.max_z, (min, max), &vertices)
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
    let bed_height_zero = bed_max_z == f64::MAX;
    if rectangle_bed {
        let eps = SCENE_EPSILON;
        let upper = if bed_height_zero {
            f64::MAX
        } else {
            extruder.height
        };
        return min[0] >= extruder.min[0] - eps
            && min[1] >= extruder.min[1] - eps
            && max[0] <= extruder.max[0] + eps
            && max[1] <= extruder.max[1] + eps
            && max[2] <= upper + eps;
    }
    match &extruder.shape {
        ExtruderShape::Rectangle { min, max } => {
            let eps = SCENE_EPSILON;
            let upper = if bed_height_zero {
                f64::MAX
            } else {
                extruder.height
            };
            vertices.iter().all(|vertex| {
                vertex.x >= min[0] - eps
                    && vertex.y >= min[1] - eps
                    && vertex.x <= max[0] + eps
                    && vertex.y <= max[1] + eps
                    && vertex.z <= upper + eps
            })
        }
        ExtruderShape::Circle(circle) => circle_contains(circle, bed_max_z, vertices),
        ExtruderShape::Invalid => true,
    }
}

fn circle_contains(circle: &Circle, bed_max_z: f64, vertices: &[Point3d]) -> bool {
    let radius = circle.radius + SCENE_EPSILON;
    vertices.iter().all(|vertex| {
        let dx = vertex.x - circle.center[0];
        let dy = vertex.y - circle.center[1];
        let z_ok = bed_max_z == f64::MAX || vertex.z < bed_max_z + SCENE_EPSILON;
        dx * dx + dy * dy <= radius * radius && z_ok
    })
}
