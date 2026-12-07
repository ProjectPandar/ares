use crate::{Point3d, Project, Transform3d};

use super::{
    LayOnFacePlane, Matrix3Ext, dot, lay_on_face_instance, lay_on_face_planes, normal_matrix,
    normalize,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GroundFace {
    Largest,
    Normal([f64; 3]),
    Point([f64; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundFaceOutcome {
    Laid,
    PointMiss,
    NoEligibleFace,
}

pub(crate) fn apply_ground_face(project: &mut Project, selection: GroundFace) -> GroundFaceOutcome {
    let object = &project.objects()[0];
    let matrix = object.instances()[0].transform().without_translation();
    let planes = lay_on_face_planes(object, matrix);
    if planes.is_empty() {
        return GroundFaceOutcome::NoEligibleFace;
    }
    let Some(index) = select_plane(&planes, matrix, selection) else {
        return GroundFaceOutcome::PointMiss;
    };
    lay_on_face_instance(project, 0, 0, planes[index].normal);
    GroundFaceOutcome::Laid
}

fn select_plane(
    planes: &[LayOnFacePlane],
    instance_matrix_no_offset: Transform3d,
    selection: GroundFace,
) -> Option<usize> {
    match selection {
        GroundFace::Largest => {
            let largest = planes.first()?.area;
            planes
                .iter()
                .enumerate()
                .filter(|(_, plane)| plane.area >= largest * 0.999)
                .min_by(|(_, left), (_, right)| {
                    let left =
                        normalize(normal_matrix(instance_matrix_no_offset).map_vector(left.normal));
                    let right = normalize(
                        normal_matrix(instance_matrix_no_offset).map_vector(right.normal),
                    );
                    left[2].partial_cmp(&right[2]).unwrap()
                })
                .map(|(index, _)| index)
        }
        GroundFace::Normal(direction) => {
            let direction = normalize(direction);
            planes
                .iter()
                .enumerate()
                .max_by(|(_, left), (_, right)| {
                    dot(left.normal, direction)
                        .partial_cmp(&dot(right.normal, direction))
                        .unwrap()
                })
                .map(|(index, _)| index)
        }
        GroundFace::Point(point) => planes
            .iter()
            .enumerate()
            .find(|(_, plane)| {
                let point = plane.to_plane_frame.transform_point(
                    instance_matrix_no_offset
                        .transform_point(Point3d::new(point[0], point[1], point[2])),
                );
                let plane_z = plane.outline.iter().map(|point| point.z).sum::<f64>()
                    / plane.outline.len() as f64;
                (point.z - plane_z).abs() <= 0.01 && point_in_outline(point, &plane.outline)
            })
            .map(|(index, _)| index),
    }
}

fn point_in_outline(point: Point3d, outline: &[Point3d]) -> bool {
    let mut positive = false;
    let mut negative = false;
    for (current, next) in outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .take(outline.len())
    {
        let edge_x = next.x - current.x;
        let edge_y = next.y - current.y;
        let length = (edge_x * edge_x + edge_y * edge_y).sqrt();
        if length < f64::EPSILON {
            continue;
        }
        let side = (edge_x * (point.y - current.y) - edge_y * (point.x - current.x)) / length;
        positive |= side > 0.01;
        negative |= side < -0.01;
    }
    !(positive && negative)
}
