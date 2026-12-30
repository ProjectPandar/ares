//! The box of one volume through an instance (`ModelObject::instance_bounding_box`,
//! `Model.cpp:1795-1807`).

use super::super::{Point3d, ProjectVolume};
use super::merge_bbox_point;

pub(super) fn merge_instance_volume_bounds(
    bbox: &mut ([f64; 3], [f64; 3]),
    transform: crate::Transform3d,
    volume: &ProjectVolume,
) {
    let matrix = transform.then(volume.transform());
    if let Some((min, max)) = volume
        .mesh()
        .local_bounds()
        .and_then(|bounds| axis_aligned_instance_box(matrix, bounds))
    {
        for axis in 0..3 {
            bbox.0[axis] = bbox.0[axis].min(min[axis]);
            bbox.1[axis] = bbox.1[axis].max(max[axis]);
        }
    } else if let Some(hull) = volume.mesh().convex_hull_3d() {
        for &[x, y, z] in &hull.vertices {
            merge_bbox_point(
                &mut bbox.0,
                &mut bbox.1,
                matrix.transform_point(Point3d::new(f64::from(x), f64::from(y), f64::from(z))),
            );
        }
    } else {
        for vertex in volume.mesh().vertices() {
            merge_bbox_point(&mut bbox.0, &mut bbox.1, matrix.transform_point(*vertex));
        }
    }
}

/// Exact transformed box of cached local f64 bounds when every output row depends on at most
/// one input axis (translation, scale, mirror, signed axis permutation): each axis is monotone,
/// so its extrema are attained at a cached-box corner and `transform_point` gives the same f64
/// values as `ModelObject::instance_bounding_box` transforming every vertex.
fn axis_aligned_instance_box(
    matrix: crate::Transform3d,
    (min, max): ([f64; 3], [f64; 3]),
) -> Option<([f64; 3], [f64; 3])> {
    let rows = matrix.as_matrix();
    if rows[..3]
        .iter()
        .any(|row| row[..3].iter().filter(|&&value| value != 0.0).count() > 1)
    {
        return None;
    }
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for corner in 0..8 {
        let point = Point3d::new(
            if corner & 1 == 0 { min[0] } else { max[0] },
            if corner & 2 == 0 { min[1] } else { max[1] },
            if corner & 4 == 0 { min[2] } else { max[2] },
        );
        merge_bbox_point(&mut bbox.0, &mut bbox.1, matrix.transform_point(point));
    }
    Some(bbox)
}
