//! The Position and Rotation fields of one copy. They show and change the volumes of the active
//! canvas: the 3D view or the assembly view (`GizmoObjectManipulation.cpp:115-125`).

use super::{PlaterSession, check_axis};
use crate::plater::scale::{EPSILON, rounded};
use crate::plater::selection::{self, SelectionFrame, SelectionMode, SelectionOperation};
use crate::plater::{CoordinateType, PositionEdit, eigen, transformation};
use crate::{SliceError, Transform3d};

/// One copy as one view shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewedCopy {
    pub object: usize,
    pub instance: usize,
    pub frame: SelectionFrame,
}

impl PlaterSession {
    /// The absolute rotation fields' values in degrees
    /// (`update_settings_value`, `GizmoObjectManipulation.cpp:120-122`).
    pub fn viewed_rotation(&self, copy: ViewedCopy) -> Result<[f64; 3], SliceError> {
        let radians = eigen::rotation_by_quaternion(self.viewed_transform(copy)?);
        Ok(radians.map(|radians| {
            let degrees = radians * (180.0 / std::f64::consts::PI);
            if degrees.abs() < 0.001 { 0.0 } else { degrees }
        }))
    }

    /// The "Position" field (`change_position_value`, `GizmoObjectManipulation.cpp:317-349`):
    /// a move by the difference to the copy's offset on the edited axis.
    pub fn set_viewed_position(
        &mut self,
        copy: ViewedCopy,
        edit: PositionEdit,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let transform = self.viewed_transform(copy)?;
        let axis = check_axis(edit.axis)?;
        if !edit.value.is_finite() {
            return Err(SliceError::InvalidInput(
                "position value must be finite".into(),
            ));
        }
        let current = match coordinates {
            CoordinateType::World => transformation::get_offset(transform)[axis],
            CoordinateType::Object => 0.0,
        };
        if (rounded(current) - edit.value).abs() < EPSILON {
            return Ok(());
        }
        let mut displacement = [0.0; 3];
        displacement[axis] = edit.value - current;
        self.transform_viewed(
            copy,
            SelectionOperation::Translate {
                displacement,
                coordinates,
            },
        )
    }

    /// An absolute rotation field edit (`change_absolute_rotation_value`,
    /// `GizmoObjectManipulation.cpp:370-398`): a world rotation by the change.
    pub fn set_viewed_rotation(
        &mut self,
        copy: ViewedCopy,
        axis: usize,
        degrees: f64,
    ) -> Result<(), SliceError> {
        let axis = check_axis(axis)?;
        if !degrees.is_finite() {
            return Err(SliceError::InvalidInput(
                "rotation angle must be finite".into(),
            ));
        }
        let mut radians = [0.0; 3];
        radians[axis] =
            (std::f64::consts::PI / 180.0) * (degrees - self.viewed_rotation(copy)?[axis]);
        self.transform_viewed(copy, SelectionOperation::Rotate { radians })
    }

    /// [`set_viewed_position`](Self::set_viewed_position) in the 3D view.
    pub fn set_instance_position(
        &mut self,
        object: usize,
        instance: usize,
        edit: PositionEdit,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        self.set_viewed_position(prepared(object, instance), edit, coordinates)
    }

    /// [`viewed_rotation`](Self::viewed_rotation) in the 3D view.
    pub fn absolute_rotation(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<[f64; 3], SliceError> {
        self.viewed_rotation(prepared(object, instance))
    }

    /// [`set_viewed_rotation`](Self::set_viewed_rotation) in the 3D view.
    pub fn set_absolute_rotation(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
        degrees: f64,
    ) -> Result<(), SliceError> {
        self.set_viewed_rotation(prepared(object, instance), axis, degrees)
    }

    fn viewed_transform(&self, copy: ViewedCopy) -> Result<Transform3d, SliceError> {
        let prepared = self.instance_transform(copy.object, copy.instance)?;
        Ok(match copy.frame {
            SelectionFrame::Prepare => prepared,
            SelectionFrame::Assemble => self.project.assemble_transform(copy.object, copy.instance),
        })
    }

    fn transform_viewed(
        &mut self,
        copy: ViewedCopy,
        operation: SelectionOperation,
    ) -> Result<(), SliceError> {
        let keys =
            selection::selection_keys_of_instances(&self.project, &[(copy.object, copy.instance)]);
        self.transform_selection(SelectionMode::Instance, &keys, operation, copy.frame)
    }
}

fn prepared(object: usize, instance: usize) -> ViewedCopy {
    ViewedCopy {
        object,
        instance,
        frame: SelectionFrame::Prepare,
    }
}
