//! PrintObject::bounding_box.
use crate::{
    Point3d, ProjectObject, ProjectVolumeType, Transform3d,
    geometry::{BoundingBox, CoordinateScale, Point},
};

pub(in crate::project_slice) fn object(
    object: &ProjectObject,
    transform: Transform3d,
    scale: CoordinateScale,
) -> BoundingBox {
    // Model.cpp:1761-1775 / PrintObject.cpp:143-162: raw bounds use the first
    // model instance's no-offset transform; a differing instance z-rotation is
    // then applied to the raw bounding box if it exceeds EPSILON.
    let original = object.instances()[0].transform();
    let first = original.without_translation();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for volume in object.volumes() {
        if volume.volume_type() != ProjectVolumeType::ModelPart {
            continue;
        }
        let matrix = first.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(Point3d::new(
                f64::from(vertex.x as f32),
                f64::from(vertex.y as f32),
                f64::from(vertex.z as f32),
            ));
            for (axis, value) in [point.x, point.y].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
    }
    let angle = crate::project_slice::centering::rotation_diff_z(original, transform);
    let (min_x, max_x, min_y, max_y) = if angle.abs() > 1e-4 {
        let (s, c) = angle.sin_cos();
        let mut rotated_min = [f64::INFINITY; 2];
        let mut rotated_max = [f64::NEG_INFINITY; 2];
        for [x, y] in [
            [min[0], min[1]],
            [max[0], min[1]],
            [max[0], max[1]],
            [min[0], max[1]],
        ] {
            let point = [c * x - s * y, s * x + c * y];
            for (axis, value) in point.into_iter().enumerate() {
                rotated_min[axis] = rotated_min[axis].min(value);
                rotated_max[axis] = rotated_max[axis].max(value);
            }
        }
        (
            rotated_min[0],
            rotated_max[0],
            rotated_min[1],
            rotated_max[1],
        )
    } else {
        (min[0], max[0], min[1], max[1])
    };
    // PrintObject.cpp:112 truncates m_size before Print.hpp:347 halves it.
    let half_x = ((max_x - min_x) / scale.factor()) as i64 / 2;
    let half_y = ((max_y - min_y) / scale.factor()) as i64 / 2;
    BoundingBox::new(Point::new(-half_x, -half_y), Point::new(half_x, half_y))
}
