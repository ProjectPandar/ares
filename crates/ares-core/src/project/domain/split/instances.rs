//! `Model.cpp:2338-2352`: split-result instance offsets and assemble transforms.

use super::super::{Point3d, ProjectInstance, Transform3d};
use crate::SliceError;

pub(super) fn shifted_instances(
    instances: &[ProjectInstance],
    volume_offset: Point3d,
    object_id: u32,
) -> Result<Vec<ProjectInstance>, SliceError> {
    instances
        .iter()
        .cloned()
        .map(|mut instance| {
            instance.object_id = object_id;
            let linear_inverse = instance
                .transform
                .without_translation()
                .try_inverse_affine()
                .ok_or_else(|| {
                    SliceError::InvalidInput("instance transform is not invertible".to_owned())
                })?;
            instance.transform = instance.transform.translated(volume_offset);
            let copy = instance.transform.with_translation(Point3d::new(
                -volume_offset.x,
                -volume_offset.y,
                -volume_offset.z,
            ));
            let copy_inverse = copy.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("instance transform is not invertible".to_owned())
            })?;
            let new_instance_inverse = copy_inverse.then(linear_inverse);
            let assemble_matrix = instance
                .assemble()
                .map_or(Transform3d::IDENTITY, |(transform, _)| transform);
            instance.set_assemble((
                assemble_matrix.then(new_instance_inverse),
                [volume_offset.x, volume_offset.y, volume_offset.z],
            ));
            Ok(instance)
        })
        .collect()
}
