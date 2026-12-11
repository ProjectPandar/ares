use super::{Object, SavedModel};
use crate::SliceError;

pub(crate) fn placed_stl_model(
    project: &crate::Project,
    source_offset: Option<[f32; 3]>,
    keep_instance_pose: bool,
) -> Result<SavedModel, SliceError> {
    Ok(SavedModel {
        objects: project
            .objects()
            .iter()
            .map(|object| Object::from_placed_stl_object(object, source_offset, keep_instance_pose))
            .collect::<Result<_, _>>()?,
        orca_version: None,
        thumbnails: Vec::new(),
    })
}
