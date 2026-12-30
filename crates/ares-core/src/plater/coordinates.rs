//! World and Object coordinates for the Position, Scale and Size fields of one copy
//! (`GizmoObjectManipulation.cpp:115-205, 317-349, 408-498`; `Selection.cpp:1279-1341,
//! 1627-1706` at OrcaSlicer 2.5.0 `40ecc66f7`). See
//! `docs/architecture/2026-12-23-plater-object-coordinates.md`.

use std::collections::BTreeSet;

use super::eigen::{scale_transform, translation_transform};
use super::plate_list::InstanceKey;
use super::scale::{EPSILON, rounded};
use super::selection::{self, SyncRotationType, TransformationType};
use super::session::check_axis;
use super::transformation::{affine, linear};
use super::{PlaterSession, transformation};
use crate::geometry::{Matrix3, compute_rotation_scaling};
use crate::{Point3d, Project, SliceError, Transform3d};

/// `ECoordinatesType` (`GUI_Geometry.hpp:7`), restricted to the two types one whole copy offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordinateType {
    World,
    Object,
}

/// One Position field edit: the axis and the new coordinate (`GizmoObjectManipulation::change_position_value`).
#[derive(Clone, Copy, Debug)]
pub struct PositionEdit {
    pub axis: usize,
    pub value: f64,
}

fn linear_vector(matrix: Matrix3, vector: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        matrix[row][0] * vector[0] + matrix[row][1] * vector[1] + matrix[row][2] * vector[2]
    })
}

fn merge(bbox: &mut ([f64; 3], [f64; 3]), point: Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        bbox.0[axis] = bbox.0[axis].min(value);
        bbox.1[axis] = bbox.1[axis].max(value);
    }
}

fn size((min, max): ([f64; 3], [f64; 3])) -> [f64; 3] {
    std::array::from_fn(|axis| max[axis] - min[axis])
}

fn columns(matrix: Matrix3) -> [[f64; 3]; 3] {
    std::array::from_fn(|axis| [matrix[0][axis], matrix[1][axis], matrix[2][axis]])
}

/// `Selection::get_bounding_box_in_reference_system(Instance)` (`Selection.cpp:1126-1196`):
/// the box along the instance's rotation axes, without its scale or mirror factor (`:1139-1142`).
fn oriented_box(project: &Project, key: InstanceKey, axes: &[[f64; 3]; 3]) -> ([f64; 3], [f64; 3]) {
    let transform = selection::instance_transform(project, key);
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in project.objects()[key.0].volumes() {
        let world = transform.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = world.transform_point(*vertex);
            let world = [point.x, point.y, point.z];
            for (axis, direction) in axes.iter().enumerate() {
                let component =
                    direction[0] * world[0] + direction[1] * world[1] + direction[2] * world[2];
                bbox.0[axis] = bbox.0[axis].min(component);
                bbox.1[axis] = bbox.1[axis].max(component);
            }
        }
    }
    let center_local: [f64; 3] = std::array::from_fn(|axis| 0.5 * (bbox.0[axis] + bbox.1[axis]));
    let center: [f64; 3] = std::array::from_fn(|row| {
        axes[0][row] * center_local[0]
            + axes[1][row] * center_local[1]
            + axes[2][row] * center_local[2]
    });
    (center, size(bbox))
}

fn object_axes(project: &Project, key: InstanceKey) -> [[f64; 3]; 3] {
    let transform = selection::instance_transform(project, key);
    columns(linear(
        transformation::without_scaling_factor(transform).without_translation(),
    ))
}

fn object_box_size(project: &Project, key: InstanceKey) -> [f64; 3] {
    oriented_box(project, key, &object_axes(project, key)).1
}

/// `Selection::get_full_unscaled_instance_local_bounding_box` (`Selection.cpp:1088-1105`):
/// every volume's box in the object's own frame, ignoring the instance matrix.
fn local_box_size(project: &Project, key: InstanceKey) -> [f64; 3] {
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in project.objects()[key.0].volumes() {
        let transform = volume.transform();
        for vertex in volume.mesh().vertices() {
            merge(&mut bbox, transform.transform_point(*vertex));
        }
    }
    size(bbox)
}

fn position_fields(project: &Project, key: InstanceKey, coordinates: CoordinateType) -> [f64; 3] {
    match coordinates {
        CoordinateType::World => {
            transformation::get_offset(selection::instance_transform(project, key))
        }
        CoordinateType::Object => [0.0; 3],
    }
}

/// The Scale, Size and `m_unscale_size` field values (`update_settings_value`,
/// `GizmoObjectManipulation.cpp:127-145`).
pub(super) fn field_values(
    project: &Project,
    key: InstanceKey,
    coordinates: CoordinateType,
) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let (box_size, unscaled) = match coordinates {
        CoordinateType::World => (
            selection::world_box_size(project, key),
            selection::unscaled_instance_box_size(project, key, true),
        ),
        CoordinateType::Object => (object_box_size(project, key), local_box_size(project, key)),
    };
    let scale = std::array::from_fn(|axis| {
        if unscaled[axis] > 0.0 {
            box_size[axis] / unscaled[axis] * 100.0
        } else {
            100.0
        }
    });
    (scale, box_size, unscaled)
}

pub(super) fn full_unscaled_size(
    project: &Project,
    key: InstanceKey,
    coordinates: CoordinateType,
) -> [f64; 3] {
    match coordinates {
        CoordinateType::World => selection::unscaled_instance_box_size(project, key, false),
        CoordinateType::Object => local_box_size(project, key),
    }
}

/// `Selection::translate` in Object coordinates (`Selection.cpp:1288-1290`), then the
/// `synchronize_unselected_instances(NONE)` and `ensure_not_below_bed` steps (`:1328-1335`).
pub(super) fn translate_selection(
    project: &mut Project,
    selected: &BTreeSet<InstanceKey>,
    displacement: [f64; 3],
    coordinates: CoordinateType,
) {
    if coordinates == CoordinateType::World {
        selection::translate_selection(project, selected, displacement);
        return;
    }
    let old: Vec<_> = selected
        .iter()
        .map(|&key| {
            let transform = selection::instance_transform(project, key);
            let rotation = linear(transformation::rotation_matrix(transform));
            let delta = linear_vector(rotation, displacement);
            let mut rows = *transform.as_matrix();
            for (row, value) in delta.into_iter().enumerate() {
                rows[row][3] += value;
            }
            project.set_instance_transform(key.0, key.1, Transform3d::from_rows(rows));
            (key, transform)
        })
        .collect();
    selection::synchronize_unselected_instances(project, &old, SyncRotationType::None);
    selection::ensure_not_below_bed(project);
}

/// `GizmoObjectManipulation::change_position_value` (`GizmoObjectManipulation.cpp:317-349`).
pub(super) fn set_position(
    session: &mut PlaterSession,
    key: InstanceKey,
    edit: PositionEdit,
    coordinates: CoordinateType,
) -> Result<(), SliceError> {
    session.check(key.0, key.1)?;
    let axis = check_axis(edit.axis)?;
    if !edit.value.is_finite() {
        return Err(SliceError::InvalidInput(
            "position value must be finite".into(),
        ));
    }
    let current = position_fields(&session.project, key, coordinates);
    if (rounded(current[axis]) - edit.value).abs() < EPSILON {
        return Ok(());
    }
    let mut displacement = [0.0; 3];
    displacement[axis] = edit.value - current[axis];
    session.translate_instances_in(&[key], displacement, coordinates)
}

/// `Selection::scale_and_translate` (`Selection.cpp:1627-1706`) in Object coordinates.
fn scale_object(
    project: &mut Project,
    key: InstanceKey,
    (scale, transformation_type): ([f64; 3], TransformationType),
) {
    let relative: [f64; 3] = match transformation_type {
        TransformationType::Absolute => {
            let current = object_box_size(project, key);
            let original = local_box_size(project, key);
            std::array::from_fn(|axis| {
                if current[axis] > 0.0 {
                    original[axis] * scale[axis] / current[axis]
                } else {
                    1.0
                }
            })
        }
        TransformationType::Relative => scale,
    };
    let transform = selection::instance_transform(project, key);
    let offset = transformation::get_offset(transform);
    let selected = BTreeSet::from([key]);
    let center = selection::selection_bounding_box_center(project, &selected);
    let world_pivot = std::array::from_fn(|axis| center[axis] - offset[axis]);
    let Some(inverse) = transform.without_translation().try_inverse_affine() else {
        return;
    };
    let local_pivot = linear_vector(linear(inverse), world_pivot);
    let (rotation, inst_scale) = compute_rotation_scaling(linear(transform));
    let scale_trafo = affine(inst_scale, [0.0; 3]).then(scale_transform(relative));
    let edited = translation_transform(world_pivot)
        .then(translation_transform(offset))
        .then(affine(rotation, [0.0; 3]))
        .then(scale_trafo)
        .then(translation_transform(local_pivot.map(|value| -value)));
    project.set_instance_transform(key.0, key.1, edited);
    selection::synchronize_unselected_instances(
        project,
        &[(key, transform)],
        SyncRotationType::General,
    );
}

pub(super) fn scale(
    project: &mut Project,
    key: InstanceKey,
    factor: ([f64; 3], TransformationType),
    coordinates: CoordinateType,
) -> Result<(), crate::SliceError> {
    match coordinates {
        CoordinateType::World => selection::scale(project, key, factor),
        CoordinateType::Object => {
            scale_object(project, key, factor);
            Ok(())
        }
    }
}

/// The Object/World handle frame and Object move axes of one copy
/// (`Selection.cpp:1126-1200`, `Selection.cpp:1288-1290`, `Geometry.cpp:431-464, 624-628`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstanceFrame {
    /// World centre of the oriented box (`get_bounding_box_in_current_reference_system`).
    pub center: [f64; 3],
    /// World `Selection::setup_cache` dragging centre (the box pivot used by scale).
    pub pivot: [f64; 3],
    /// Box size along the frame axes.
    pub size: [f64; 3],
    /// World directions of local X, Y, Z from `reset_scaling_factor` (handles).
    pub axes: [[f64; 3]; 3],
    /// World directions of local X, Y, Z from `get_rotation_matrix` (Object move).
    pub move_axes: [[f64; 3]; 3],
}

impl PlaterSession {
    /// The handle frame and Object move axes of one copy.
    pub fn instance_frame(
        &self,
        object: usize,
        instance: usize,
        coordinates: CoordinateType,
    ) -> Result<InstanceFrame, SliceError> {
        self.check(object, instance)?;
        let key = (object, instance);
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let (axes, move_axes) = match coordinates {
            CoordinateType::World => (identity, identity),
            CoordinateType::Object => (
                object_axes(&self.project, key),
                columns(linear(transformation::rotation_matrix(
                    selection::instance_transform(&self.project, key),
                ))),
            ),
        };
        let (center, size) = oriented_box(&self.project, key, &axes);
        let pivot = selection::selection_bounding_box_center(&self.project, &BTreeSet::from([key]));
        Ok(InstanceFrame {
            center,
            pivot,
            size,
            axes,
            move_axes,
        })
    }
}
