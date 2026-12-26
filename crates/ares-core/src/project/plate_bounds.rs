//! Printable plate bounds shared by the plater and saved project export.

use crate::ProjectSettings;

pub(crate) type Shape = ([f64; 2], [f64; 2]);
pub(crate) type BoundingBox = ([f64; 3], [f64; 3]);

/// `BuildVolume::SceneEpsilon` (`BuildVolume.hpp:110`, `libslic3r.h:57`).
pub(crate) const SCENE_EPSILON: f64 = 1e-4;

pub(crate) fn shape(settings: &ProjectSettings) -> Shape {
    let area = &settings.printer.remaining.printable_area.0;
    if area.is_empty() {
        return ([0.0; 2], [0.0; 2]);
    }
    let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
    for point in area {
        min = [min[0].min(point.x), min[1].min(point.y)];
        max = [max[0].max(point.x), max[1].max(point.y)];
    }
    (min, max)
}

/// Integer dimensions set the grid spacing (`OrcaSlicer.cpp:4371-4374`).
pub(crate) fn dimensions((min, max): Shape) -> (i32, i32) {
    ((max[0] - min[0]) as i32, (max[1] - min[1]) as i32)
}

/// `PartPlate::get_build_volume(false)` (`PartPlate.cpp:5255-5273`) uses the
/// translated printable shape, including its offset from the grid origin.
pub(crate) fn build_volume((min, max): Shape, origin: [f64; 2], height: i32) -> BoundingBox {
    (
        [
            min[0] + origin[0] - SCENE_EPSILON,
            min[1] + origin[1] - SCENE_EPSILON,
            -SCENE_EPSILON,
        ],
        [
            max[0] + origin[0] + SCENE_EPSILON,
            max[1] + origin[1] + SCENE_EPSILON,
            f64::from(height) + SCENE_EPSILON,
        ],
    )
}

/// Touching an expanded face alone does not count (`BoundingBox.hpp:170-173`).
pub(crate) fn intersects((min, max): BoundingBox, bbox: &BoundingBox) -> bool {
    (0..3).all(|axis| min[axis] < bbox.1[axis] && max[axis] > bbox.0[axis])
}
