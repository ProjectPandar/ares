//! `BuildVolume` extruder printable areas (`BuildVolume.cpp:94-173,444-531`):
//! the per-nozzle area and height volume state used by the extruder placement
//! notices. The bed volume itself stays in `print_volume.rs`.

use super::bounds::placement_bounds;
use super::extents;
use super::object_state;
use super::object_state::ObjectStateOptions;
use super::{BedShape, Circle, ObjectState, PrintVolume, SCENE_EPSILON};
use crate::Nullable;
use crate::bed_shape::classify::{fit_circle, is_scaled_rectangle};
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
        let (min, max, sinking) = placement_bounds(volume, matrix);
        if max[2] < 0.0 {
            return ObjectState::Below;
        }
        self.mesh_state(
            volume,
            matrix,
            (min, max),
            ObjectStateOptions {
                use_hull: !sinking,
                may_be_below_bed: sinking,
                convex: false,
            },
        )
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
        if matches!(self.shape, BedShape::Rectangle { .. }) {
            return Some(
                self.extruders
                    .iter()
                    .map(|extruder| extruder_bbox_contains(extruder, (min, max)))
                    .collect(),
            );
        }
        Some(
            self.extruders
                .iter()
                .map(|extruder| {
                    extruder_object_contains(extruder, volume, matrix, !sinking, self.max_z)
                })
                .collect(),
        )
    }
}

fn extruder_bbox_contains(extruder: &ExtruderVolume, (min, max): ([f64; 3], [f64; 3])) -> bool {
    if extruder.same_with_bed {
        return true;
    }
    let eps = SCENE_EPSILON;
    min[0] >= extruder.min[0] - eps
        && min[1] >= extruder.min[1] - eps
        && max[0] <= extruder.max[0] + eps
        && max[1] <= extruder.max[1] + eps
        && max[2] <= extruder.height + eps
}

fn extruder_object_contains(
    extruder: &ExtruderVolume,
    volume: &ProjectVolume,
    matrix: Transform3d,
    use_hull: bool,
    bed_max_z: f64,
) -> bool {
    if extruder.same_with_bed {
        return true;
    }
    match &extruder.shape {
        ExtruderShape::Invalid => true,
        ExtruderShape::Rectangle { min, max } => {
            let max_z = if bed_max_z == f64::MAX {
                f32::INFINITY
            } else {
                (extruder.height + SCENE_EPSILON) as f32
            };
            let min_x = (min[0] - SCENE_EPSILON) as f32;
            let min_y = (min[1] - SCENE_EPSILON) as f32;
            let max_x = (max[0] + SCENE_EPSILON) as f32;
            let max_y = (max[1] + SCENE_EPSILON) as f32;
            object_state::object_state(
                volume,
                matrix,
                ObjectStateOptions {
                    use_hull,
                    may_be_below_bed: false,
                    convex: true,
                },
                |point| {
                    point[0] >= min_x
                        && point[1] >= min_y
                        && point[0] <= max_x
                        && point[1] <= max_y
                        && point[2] <= max_z
                },
            ) == ObjectState::Inside
        }
        ExtruderShape::Circle(circle) => {
            let circle = object_state::Circlef::new(circle);
            object_state::object_state(
                volume,
                matrix,
                ObjectStateOptions {
                    use_hull,
                    may_be_below_bed: false,
                    convex: true,
                },
                |point| circle.contains(bed_max_z, point),
            ) == ObjectState::Inside
        }
    }
}
