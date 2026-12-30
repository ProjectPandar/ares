//! Printable-area bounding-box helpers used by the print-volume checks.

use crate::plater::SINKING_Z_THRESHOLD;
use crate::{Point3d, Transform3d, geometry::ConvexHull3d};

use super::convex::point_in_convex;
use super::object_state::ObjectStateOptions;
use super::{BedShape, ObjectState, PrintVolume, SCENE_EPSILON, object_state};
use crate::ProjectVolume;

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
    pub(super) fn mesh_state(
        &self,
        volume: &ProjectVolume,
        matrix: Transform3d,
        (hull_min, hull_max): ([f64; 3], [f64; 3]),
        options: ObjectStateOptions,
    ) -> ObjectState {
        if matches!(self.shape, BedShape::Rectangle { .. }) && hull_max[2] < 0.0 {
            return ObjectState::Below;
        }
        if !overlaps_inflated_bounds(self.bed_min, self.bed_max, hull_min, hull_max) {
            return ObjectState::Outside;
        }
        match &self.shape {
            BedShape::Rectangle { min, max } => {
                self.volume_state_bbox(hull_min, hull_max, *min, *max)
            }
            BedShape::Invalid => ObjectState::Inside,
            BedShape::Circle(circle) => {
                let circle = object_state::Circlef::new(circle);
                object_state::object_state(
                    volume,
                    matrix,
                    ObjectStateOptions {
                        convex: true,
                        ..options
                    },
                    |point| circle.contains(self.max_z, point),
                )
            }
            BedShape::Convex { hull } => object_state::object_state(
                volume,
                matrix,
                ObjectStateOptions {
                    convex: true,
                    ..options
                },
                |point| self.hull_contains(hull, point),
            ),
            BedShape::Custom { hull } => object_state::object_state(
                volume,
                matrix,
                ObjectStateOptions {
                    convex: false,
                    ..options
                },
                |point| self.hull_contains(hull, point),
            ),
        }
    }

    fn hull_contains(&self, hull: &[[f64; 2]], point: [f32; 3]) -> bool {
        let z_ok = self.max_z == f64::MAX || f64::from(point[2]) < self.max_z + SCENE_EPSILON;
        z_ok && point_in_convex(hull, [f64::from(point[0]), f64::from(point[1])])
    }
}

/// The transformed bounds used by the placement checks: the convex-hull box
/// normally, or `TriangleMesh::transformed_bounding_box(trafo, 0.0)` for a
/// sinking volume (`3DScene.cpp:1454-1462`). The bool reports whether the
/// volume is sinking.
pub(super) fn placement_bounds(
    volume: &crate::ProjectVolume,
    matrix: Transform3d,
) -> ([f64; 3], [f64; 3], bool) {
    let hull_bounds = hull_or_vertices_bounds(volume, matrix);
    let sinking = hull_bounds.0[2] < SINKING_Z_THRESHOLD && hull_bounds.1[2] >= SINKING_Z_THRESHOLD;
    if !sinking {
        return (hull_bounds.0, hull_bounds.1, false);
    }
    let bounds = above_bed_bounds(volume, matrix);
    if bounds.0[0] == f64::INFINITY {
        return (hull_bounds.0, hull_bounds.1, true);
    }
    (bounds.0, bounds.1, true)
}

fn hull_or_vertices_bounds(
    volume: &crate::ProjectVolume,
    matrix: Transform3d,
) -> ([f64; 3], [f64; 3]) {
    if let Some(hull) = volume.mesh().convex_hull_3d() {
        return transformed_hull_bounds(hull, matrix);
    }
    let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for point in volume.mesh().vertices() {
        let point = matrix.transform_point(*point);
        extend_bounds(
            &mut bounds,
            [point.x as f32, point.y as f32, point.z as f32],
        );
    }
    bounds
}

fn extend_bounds(bounds: &mut ([f64; 3], [f64; 3]), point: [f32; 3]) {
    for (axis, value) in point.into_iter().enumerate() {
        let value = f64::from(value);
        bounds.0[axis] = bounds.0[axis].min(value);
        bounds.1[axis] = bounds.1[axis].max(value);
    }
}

fn edge_crossing(p1: [f32; 3], p2: [f32; 3]) -> [f32; 3] {
    let t = -p1[2] / (p2[2] - p1[2]);
    [
        p1[0] + (p2[0] - p1[0]) * t,
        p1[1] + (p2[1] - p1[1]) * t,
        0.0,
    ]
}

fn extend_crossings(
    bounds: &mut ([f64; 3], [f64; 3]),
    (vertices, sides): (&[[f32; 3]], &[i8]),
    triangles: &[[u32; 3]],
) {
    for triangle in triangles {
        let s = triangle.map(|index| sides[index as usize]);
        let crosses =
            s.iter().copied().min().unwrap_or(0) < 0 && s.iter().copied().max().unwrap_or(0) > 0;
        if !crosses {
            continue;
        }
        for edge in [(0, 1), (1, 2), (2, 0)] {
            if s[edge.0] * s[edge.1] == -1 {
                let p1 = vertices[triangle[edge.0] as usize];
                let p2 = vertices[triangle[edge.1] as usize];
                extend_bounds(bounds, edge_crossing(p1, p2));
            }
        }
    }
}

fn above_bed_bounds(volume: &crate::ProjectVolume, matrix: Transform3d) -> ([f64; 3], [f64; 3]) {
    let mesh = volume.mesh();
    let vertices: Vec<[f32; 3]> = mesh
        .vertices()
        .iter()
        .map(|vertex| matrix.transform_point_f32(*vertex))
        .collect();
    let sides: Vec<i8> = vertices
        .iter()
        .map(|point| {
            if point[2] > 0.0 {
                1
            } else if point[2] < 0.0 {
                -1
            } else {
                0
            }
        })
        .collect();
    let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (point, &side) in vertices.iter().zip(&sides) {
        if side >= 0 {
            extend_bounds(&mut bounds, *point);
        }
    }
    if sides.iter().any(|&side| side < 0) {
        extend_crossings(&mut bounds, (&vertices, &sides), mesh.triangles());
    }
    bounds
}
