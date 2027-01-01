//! The "Scale ratios" and "Size" fields of one instance in world coordinates
//! (`GizmoObjectManipulation.cpp:115-150, 408-490, 609-616` at v2.5.0-beta `345efec64`), through
//! `Selection::scale` (`Selection.cpp:1475-1478, 1627-1719`) with the instance sync (`:3045`) and
//! `GLCanvas3D::do_scale` (`GLCanvas3D.cpp:5889-5985`). See `docs/architecture/web-plater-scale.md`.

use super::plate_list::InstanceKey;
use super::selection::{
    self, SelectionFrame, SelectionMode, SelectionOperation, TransformationType,
};
use super::session::check_axis;
use super::{CoordinateType, PlaterSession};
use crate::SliceError;

/// `MAX_NUM` (`GizmoObjectManipulation.cpp:45`).
const MAX_NUM: f64 = 9999.99;

/// `EPSILON` (`libslic3r.h:52`).
pub(super) const EPSILON: f64 = 1e-4;

/// One field edit: the axis edited, its new value (percent for a scale, mm for a size) and the
/// panel's uniform toggle (`m_uniform_scale`, `GizmoObjectManipulation.hpp:99`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleEdit {
    pub axis: usize,
    pub value: f64,
    pub uniform: bool,
}

/// The panel's cached values for a single full instance in world coordinates
/// (`update_settings_value`, `GizmoObjectManipulation.cpp:132-134`).
struct Fields {
    scale: [f64; 3],
    size: [f64; 3],
    unscale_size: [f64; 3],
}

impl Fields {
    fn read(session: &PlaterSession, key: InstanceKey, coordinates: CoordinateType) -> Self {
        let (scale, size, unscale_size) =
            super::coordinates::field_values(&session.project, key, coordinates);
        Self {
            scale,
            size,
            unscale_size,
        }
    }
}

/// `m_cache.*_rounded` (`GizmoObjectManipulation.cpp:251-252`): the value the field shows.
pub(super) fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

impl PlaterSession {
    /// The scale (percent) and size (mm) the fields show (`update_settings_value`, `:115-150`).
    pub fn scale_and_size(
        &self,
        object: usize,
        instance: usize,
        coordinates: CoordinateType,
    ) -> Result<([f64; 3], [f64; 3]), SliceError> {
        self.check(object, instance)?;
        let fields = Fields::read(self, (object, instance), coordinates);
        Ok((fields.scale, fields.size))
    }

    /// A "Scale ratios" edit (`change_scale_value`, `:408-430`): a value at or below zero, or
    /// the one the field shows, changes nothing.
    pub fn set_scale(
        &mut self,
        object: usize,
        instance: usize,
        edit: ScaleEdit,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let axis = check_axis(edit.axis)?;
        if !edit.value.is_finite() {
            return Err(SliceError::InvalidInput(
                "scale value must be finite".into(),
            ));
        }
        let fields = Fields::read(self, (object, instance), coordinates);
        if edit.value <= 0.0 || (rounded(fields.scale[axis]) - edit.value).abs() < EPSILON {
            return Ok(());
        }
        let mut scale = fields.scale;
        scale[axis] = edit.value;
        let scale = scale.map(|value| value / 100.0);
        self.do_scale(
            (object, instance),
            (edit, scale),
            fields.unscale_size,
            coordinates,
        )
    }

    /// A "Size" edit (`change_size_value`, `:433-460`), relative to the full unscaled instance
    /// box in world coordinates.
    pub fn set_size(
        &mut self,
        object: usize,
        instance: usize,
        edit: ScaleEdit,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let axis = check_axis(edit.axis)?;
        if !edit.value.is_finite() {
            return Err(SliceError::InvalidInput("size value must be finite".into()));
        }
        let fields = Fields::read(self, (object, instance), coordinates);
        if edit.value <= 0.0 || (rounded(fields.size[axis]) - edit.value).abs() < EPSILON {
            return Ok(());
        }
        let mut size = fields.size;
        size[axis] = edit.value;
        let ref_size =
            super::coordinates::full_unscaled_size(&self.project, (object, instance), coordinates);
        if !(ref_size[axis] > 0.0 && ref_size[axis].is_finite()) {
            return Ok(());
        }
        let scale = std::array::from_fn(|i| {
            if ref_size[i] > 0.0 {
                size[i] / ref_size[i]
            } else {
                1.0
            }
        });
        self.do_scale(
            (object, instance),
            (edit, scale),
            fields.unscale_size,
            coordinates,
        )
    }

    /// A scale gizmo drag step (`GLGizmoScale3D::on_mouse`, `GLGizmoScale.cpp:112-133`): the
    /// relative world `factor` about the instance's box centre, then `GLCanvas3D::do_scale`.
    pub fn scale_instance(
        &mut self,
        object: usize,
        instance: usize,
        factor: [f64; 3],
    ) -> Result<(), SliceError> {
        self.scale_instance_in(object, instance, factor, CoordinateType::World)
    }

    /// A relative scale drag step in `coordinates`.
    pub fn scale_instance_in(
        &mut self,
        object: usize,
        instance: usize,
        factor: [f64; 3],
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        if !factor
            .iter()
            .all(|value| value.is_finite() && *value != 0.0)
        {
            return Err(SliceError::InvalidInput(
                "scale factor must be finite and non-zero".into(),
            ));
        }
        self.scale_and_drop(
            (object, instance),
            (factor, TransformationType::Relative),
            coordinates,
        )
    }

    /// `GizmoObjectManipulation::do_scale` (`:463-481`) with `limit_scaling_ratio` (`:484-490`),
    /// then `GLCanvas3D::do_scale` (`GLCanvas3D.cpp:5897-5962`): every instance's lowest point is
    /// kept from before the scale, the scaled object's instances are notified, and each instance
    /// drops onto the bed unless it stays sinking.
    fn do_scale(
        &mut self,
        key: InstanceKey,
        (edit, scale): (ScaleEdit, [f64; 3]),
        unscale_size: [f64; 3],
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let mut scaling_factor = if edit.uniform {
            [scale[edit.axis]; 3]
        } else {
            scale
        };
        for (factor, unscale) in scaling_factor.iter_mut().zip(unscale_size) {
            if unscale > 0.0 && *factor * unscale > MAX_NUM {
                *factor = MAX_NUM / unscale;
            }
        }
        self.scale_and_drop(
            key,
            (scaling_factor, TransformationType::Absolute),
            coordinates,
        )
    }

    /// `Selection::scale_and_translate`, then the canvas step `GLCanvas3D::do_scale` and `do_mirror`
    /// share (`GLCanvas3D.cpp:5897-5962, 6018-6080`): every instance's lowest point is kept from
    /// before, the transformed object's instances are notified, and each instance drops onto the bed
    /// unless it stays sinking.
    pub(super) fn scale_and_drop(
        &mut self,
        key: InstanceKey,
        (factor, kind): ([f64; 3], TransformationType),
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let keys = selection::selection_keys_of_instances(&self.project, &[key]);
        self.transform_selection(
            SelectionMode::Instance,
            &keys,
            SelectionOperation::Scale {
                factor,
                coordinates,
                absolute: matches!(kind, TransformationType::Absolute),
            },
            SelectionFrame::Prepare,
        )
    }
}
