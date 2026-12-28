//! Printable-area bounding-box helpers used by the print-volume checks.

use crate::Point3d;

use super::SCENE_EPSILON;

/// `BuildVolume.cpp:30-32`: printable-area xy extents.
pub(super) fn extents(area: &[crate::Point2d]) -> ([f64; 2], [f64; 2]) {
    let Some(first) = area.first() else {
        // `BoundingBoxBase()` defaults to a zero-origin point box.
        return ([0.0; 2], [0.0; 2]);
    };
    let mut min = [first.x, first.y];
    let mut max = [first.x, first.y];
    for point in &area[1..] {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
    }
    (min, max)
}

/// `Model.cpp:3996-3997`: inclusive overlap between the `SceneEpsilon`-inflated
/// bed bounds and the transformed volume's xy bounding box.
pub(super) fn overlaps_inflated_bounds(min: [f64; 2], max: [f64; 2], vertices: &[Point3d]) -> bool {
    let bounds_min = [
        vertices.iter().map(|v| v.x).fold(f64::INFINITY, f64::min),
        vertices.iter().map(|v| v.y).fold(f64::INFINITY, f64::min),
    ];
    let bounds_max = [
        vertices
            .iter()
            .map(|v| v.x)
            .fold(f64::NEG_INFINITY, f64::max),
        vertices
            .iter()
            .map(|v| v.y)
            .fold(f64::NEG_INFINITY, f64::max),
    ];
    let inflated_min = [min[0] - SCENE_EPSILON, min[1] - SCENE_EPSILON];
    let inflated_max = [max[0] + SCENE_EPSILON, max[1] + SCENE_EPSILON];
    bounds_min[0] <= inflated_max[0]
        && bounds_max[0] >= inflated_min[0]
        && bounds_min[1] <= inflated_max[1]
        && bounds_max[1] >= inflated_min[1]
}
