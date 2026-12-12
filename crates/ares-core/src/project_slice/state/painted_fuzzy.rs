//! Admission boundary for the bounded PrintApply/MMS/FuzzySkin painted rewrite.
use crate::{
    Project, ProjectVolumeType, SliceError,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<(), SliceError> {
    if !project
        .objects()
        .iter()
        .any(|object| object.is_fuzzy_skin_painted())
    {
        return Ok(());
    }
    if !project.curr_plate_custom_gcodes().gcodes.is_empty() {
        return Err(deferred());
    }
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        let options = &object.object;
        if source.volumes().len() != 1
            || source
                .volumes()
                .iter()
                .any(|volume| volume.volume_type() != ProjectVolumeType::ModelPart)
            || options.enable_support.0
            || options.enforce_support_layers.0 > 0
            || options.raft_layers.0 != 0
            || options.xy_contour_compensation.0 != 0.0
            || options.xy_hole_compensation.0 != 0.0
        {
            return Err(deferred());
        }
    }
    Ok(())
}

fn deferred() -> SliceError {
    SliceError::InvalidInput(
        "painted fuzzy-skin composition is outside the bounded domain".to_owned(),
    )
}
