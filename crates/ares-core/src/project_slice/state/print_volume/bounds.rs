//! Printable-area bounding-box helpers used by the print-volume checks.

use crate::{Point3d, Transform3d, geometry::ConvexHull3d};

use super::{BedShape, ObjectState, PrintVolume, SCENE_EPSILON};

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
pub(super) fn overlaps_inflated_bounds(
    min: [f64; 2],
    max: [f64; 2],
    bounds_min: [f64; 3],
    bounds_max: [f64; 3],
) -> bool {
    let inflated_min = [min[0] - SCENE_EPSILON, min[1] - SCENE_EPSILON];
    let inflated_max = [max[0] + SCENE_EPSILON, max[1] + SCENE_EPSILON];
    bounds_min[0] <= inflated_max[0]
        && bounds_max[0] >= inflated_min[0]
        && bounds_min[1] <= inflated_max[1]
        && bounds_max[1] >= inflated_min[1]
}

/// `TriangleMesh::transformed_bounding_box` (`TriangleMesh.cpp:456-462`).
pub(super) fn transformed_hull_bounds(
    hull: &ConvexHull3d,
    matrix: Transform3d,
) -> ([f64; 3], [f64; 3]) {
    let point = |vertex: &[f32; 3]| {
        matrix.transform_point(Point3d::new(
            f64::from(vertex[0]),
            f64::from(vertex[1]),
            f64::from(vertex[2]),
        ))
    };
    let Some(first) = hull.vertices.first() else {
        return ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    };
    let first = point(first);
    let mut min = [first.x, first.y, first.z];
    let mut max = min;
    for vertex in hull.vertices.iter().skip(1) {
        let point = point(vertex);
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        min[2] = min[2].min(point.z);
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
        max[2] = max[2].max(point.z);
    }
    (min, max)
}

impl PrintVolume {
    pub(super) fn hull_state(
        &self,
        hull_min: [f64; 3],
        hull_max: [f64; 3],
        mesh_vertices: impl FnOnce() -> Vec<Point3d>,
    ) -> ObjectState {
        if !overlaps_inflated_bounds(self.bed_min, self.bed_max, hull_min, hull_max) {
            return ObjectState::Outside;
        }
        match &self.shape {
            BedShape::Rectangle { min, max } => {
                self.volume_state_bbox(hull_min, hull_max, *min, *max)
            }
            BedShape::Invalid => ObjectState::Inside,
            BedShape::Circle(circle) => self.object_state_circle(&mesh_vertices(), circle),
            BedShape::Convex { hull } | BedShape::Custom { hull } => {
                self.object_state_convex(&mesh_vertices(), hull)
            }
        }
    }
}
