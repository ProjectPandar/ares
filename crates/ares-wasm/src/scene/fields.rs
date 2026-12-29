//! Scene serialization fields shared with `scene.rs`.

use ares_core::{ProjectInstance, ProjectVolumeType, Transform3d};

/// `[object_id, instance_id, identify_id]`, the saved plate identity of an instance.
pub(crate) fn instance_identity(instance: &ProjectInstance) -> [u32; 3] {
    [
        instance.object_id(),
        instance.instance_id(),
        instance.saved_identify_id().unwrap_or(0),
    ]
}

pub(super) fn volume_type_name(volume_type: ProjectVolumeType) -> &'static str {
    match volume_type {
        ProjectVolumeType::ModelPart => "ModelPart",
        ProjectVolumeType::NegativeVolume => "NegativeVolume",
        ProjectVolumeType::ParameterModifier => "ParameterModifier",
        ProjectVolumeType::SupportEnforcer => "SupportEnforcer",
        ProjectVolumeType::SupportBlocker => "SupportBlocker",
    }
}

/// Affine matrix in Three.js column-major order (`Geometry::Transformation::get_matrix`,
/// `Geometry.hpp:477`).
pub(super) fn column_major(transform: Transform3d) -> [f64; 16] {
    transform.to_column_major()
}
