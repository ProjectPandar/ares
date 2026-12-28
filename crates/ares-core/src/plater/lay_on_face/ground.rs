use crate::{Point3d, Project, Transform3d};

use super::super::selection;
use super::{
    LayOnFacePlane, Matrix3Ext, dot, lay_on_face_planes, lay_on_face_rotation, normal_matrix,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProjectGroundOutcome {
    pub laid: bool,
    pub missed: bool,
}

enum InstanceGround {
    NoFace,
    Miss,
    Laid([f64; 3]),
}

fn instance_ground_normal(
    project: &Project,
    object: usize,
    instance: usize,
    selection: GroundFace,
) -> InstanceGround {
    let matrix = project.objects()[object].instances()[instance]
        .transform()
        .without_translation();
    let planes = lay_on_face_planes(&project.objects()[object], matrix);
    if planes.is_empty() {
        return InstanceGround::NoFace;
    }
    match select_plane(&planes, matrix, selection) {
        Some(index) => InstanceGround::Laid(planes[index].normal),
        None => InstanceGround::Miss,
    }
}

pub(crate) fn apply_ground_face_project(
    project: &mut Project,
    selection: GroundFace,
) -> ProjectGroundOutcome {
    let mut laid = false;
    let mut missed = false;
    for object in 0..project.objects().len() {
        for instance in 0..project.objects()[object].instances().len() {
            match instance_ground_normal(project, object, instance, selection) {
                InstanceGround::NoFace => {}
                InstanceGround::Miss => missed = true,
                InstanceGround::Laid(normal) => {
                    lay_on_face_instance(project, object, instance, normal);
                    laid = true;
                }
            }
        }
    }
    ProjectGroundOutcome { laid, missed }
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

fn lay_on_face_instance(project: &mut Project, object: usize, instance: usize, normal: [f64; 3]) {
    flatten_instance(project, object, instance, normal);
    let bbox = selection::instance_bounding_box(project, (object, instance));
    let mut placed = *project.objects()[object].instances()[instance]
        .transform()
        .as_matrix();
    placed[2][3] -= bbox.0[2];
    project.set_instance_transform(object, instance, Transform3d::from_rows(placed));
}

/// `Selection::flattening_rotate` (`Selection.cpp:1457-1463`): the instance turned about its
/// offset so that the face's `normal` points down.
pub(crate) fn flatten_instance(
    project: &mut Project,
    object: usize,
    instance: usize,
    normal: [f64; 3],
) {
    let old = project.objects()[object].instances()[instance].transform();
    let rotation = lay_on_face_rotation(normal, old.without_translation());
    let matrix = old.as_matrix();
    let offset = Transform3d::from_rows([
        [1., 0., 0., matrix[0][3]],
        [0., 1., 0., matrix[1][3]],
        [0., 0., 1., matrix[2][3]],
        [0., 0., 0., 1.],
    ]);
    project.set_instance_transform(
        object,
        instance,
        offset.then(rotation).then(old.without_translation()),
    );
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
                    left[2].total_cmp(&right[2])
                })
                .map(|(index, _)| index)
        }
        GroundFace::Normal(direction) => {
            let length = dot(direction, direction).sqrt();
            if !length.is_finite() || length <= 0.0 {
                return None;
            }
            let direction = direction.map(|component| component / length);
            planes
                .iter()
                .enumerate()
                .filter_map(|(index, plane)| {
                    let score = dot(plane.normal, direction);
                    score.is_finite().then_some((index, score))
                })
                .max_by(|(_, left), (_, right)| left.total_cmp(right))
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
