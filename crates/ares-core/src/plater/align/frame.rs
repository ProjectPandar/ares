//! Coordinate frame helpers for align and distribute
//! (`GLGizmoAlignment.cpp:24-49, 581-619, 709-717`).

use super::super::PlaterSession;
use super::super::plate_list::BoundingBox;
use super::super::selection;
use super::super::session::keys;
use super::super::transformation::{affine, linear};
use crate::geometry::Matrix3;
use crate::{CoordinateType, Point3d, Project, ProjectVolumeType, Transform3d};

pub(super) const IDENTITY: Matrix3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `GLGizmoAlignment::reference_basis` (`:581-592`): the first selected
/// instance's rotation with scaling removed for Object, world axes otherwise.
pub(super) fn basis(
    project: &Project,
    key: (usize, usize),
    coordinates: CoordinateType,
) -> Matrix3 {
    match coordinates {
        CoordinateType::World => IDENTITY,
        CoordinateType::Object => linear(
            super::super::transformation::without_scaling_factor(selection::instance_transform(
                project, key,
            ))
            .without_translation(),
        ),
    }
}

/// `world_to_frame(basis)` (`:24-30`): the transpose of an orthonormal basis.
fn to_frame(basis: Matrix3) -> Transform3d {
    let transpose: Matrix3 =
        std::array::from_fn(|row| std::array::from_fn(|column| basis[column][row]));
    affine(transpose, [0.0; 3])
}

fn merge(box_: &mut BoundingBox, point: Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        box_.0[axis] = box_.0[axis].min(value);
        box_.1[axis] = box_.1[axis].max(value);
    }
}

/// `instance_box_in_frame` (`:33-44`): the instance's model-part mesh box
/// under `basisᵀ · instance · volume`.
pub(super) fn instance_box_in_frame(
    project: &Project,
    key: (usize, usize),
    basis: Matrix3,
) -> BoundingBox {
    let base = to_frame(basis).then(selection::instance_transform(project, key));
    let mut box_ = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in project.objects()[key.0].volumes() {
        if volume.volume_type() != ProjectVolumeType::ModelPart {
            continue;
        }
        let matrix = base.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            merge(&mut box_, matrix.transform_point(*vertex));
        }
    }
    box_
}

/// `volume_box_in_frame` (`:46-49`).
pub(super) fn volume_box_in_frame(
    project: &Project,
    key: (usize, usize),
    volume: usize,
    basis: Matrix3,
) -> BoundingBox {
    let matrix = to_frame(basis)
        .then(selection::instance_transform(project, key))
        .then(project.objects()[key.0].volumes()[volume].transform());
    let mut box_ = ([f64::MAX; 3], [f64::MIN; 3]);
    for vertex in project.objects()[key.0].volumes()[volume].mesh().vertices() {
        merge(&mut box_, matrix.transform_point(*vertex));
    }
    box_
}

/// `basis * displacement` for a displacement that has only component `axis`.
pub(super) fn axis_displacement(basis: Matrix3, axis: usize, shift: f64) -> [f64; 3] {
    std::array::from_fn(|row| basis[row][axis] * shift)
}

impl PlaterSession {
    /// `Selection::translate(obj, inst, displacement)` (`Selection.cpp:1758-1772`)
    /// with the plate notification of `GLCanvas3D::do_move`.
    pub(super) fn translate_alignment(
        &mut self,
        key: (usize, usize),
        displacement: [f64; 3],
    ) -> Result<(), crate::SliceError> {
        selection::translate(&mut self.project, key, displacement);
        self.notify_instance_update(key, false)?;
        Ok(())
    }

    /// `GLCanvas3D::do_move`'s sinking/flying fix (`GLCanvas3D.cpp:5762-5774`):
    /// every Auto-Drop instance whose bottom is above the threshold is lowered
    /// onto the bed after the move.
    pub(in crate::plater) fn drop_after_alignment(&mut self) -> Result<(), crate::SliceError> {
        for key in keys(&self.project) {
            if selection::drop_after_move(&mut self.project, key) {
                self.notify_instance_update(key, false)?;
            }
        }
        Ok(())
    }
}
