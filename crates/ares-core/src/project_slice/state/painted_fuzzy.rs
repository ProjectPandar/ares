//! Admission boundary for the bounded PrintApply/MMS/FuzzySkin painted rewrite.
use crate::{
    ProcessNoiseType, Project, ProjectVolumeType, SliceError,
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
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        let options = &object.object;
        if source.volumes().iter().any(|volume| {
            !matches!(
                volume.volume_type(),
                ProjectVolumeType::ModelPart
                    | ProjectVolumeType::NegativeVolume
                    | ProjectVolumeType::ParameterModifier
            )
        }) || options.enable_support.0
            || options.enforce_support_layers.0 > 0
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
