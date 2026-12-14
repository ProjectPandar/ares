use crate::{SliceError, Transform3d};

pub(super) fn refusal(option: &str) -> SliceError {
    SliceError::InvalidInput(format!("unsupported 3MF export option {option}"))
}

/// The supported orient shape: the upstream orient loop
/// (`OrcaSlicer.cpp:5268-5288`) over one plate, one object, one instance,
/// and one normal part and one filament.
pub(super) fn supported(project: &crate::Project) -> bool {
    if project.plates().len() != 1 {
        return false;
    }
    let [object] = project.objects() else {
        return false;
    };
    if object.instances().len() != 1 {
        return false;
    }
    let [volume] = object.volumes() else {
        return false;
    };
    if volume.volume_type() != crate::ProjectVolumeType::ModelPart {
        return false;
    }
    let filaments = project
        .documents()
        .project_settings_raw
        .get("filament_settings_id")
        .map(|value| value.len());
    filaments == Some(1)
}

/// Orient admits every object of the upstream loop
/// (`OrcaSlicer.cpp:5270-5283`): one plate, each object with at least one
/// instance and exactly one normal part, and one filament.
pub(super) fn orient_supported(project: &crate::Project) -> bool {
    if project.plates().len() != 1 || project.objects().is_empty() {
        return false;
    }
    let single_parts = project.objects().iter().all(|object| {
        !object.instances().is_empty()
            && object.volumes().len() == 1
            && object.volumes()[0].volume_type() == crate::ProjectVolumeType::ModelPart
    });
    let filaments = project
        .documents()
        .project_settings_raw
        .get("filament_settings_id")
        .map(|value| value.len());
    single_parts && filaments == Some(1)
}

/// Arrange additionally needs the writer to emit the arranged (rotated)
/// instance transform, which its single-part admission requires identity
/// volume transforms for (`saved/transform.rs`).
pub(super) fn arrange_supported(project: &crate::Project) -> bool {
    if !supported(project) {
        return false;
    }
    let [object] = project.objects() else {
        return false;
    };
    let [volume] = object.volumes() else {
        return false;
    };
    volume.transform() == Transform3d::IDENTITY
        && volume.source_transform() == Transform3d::IDENTITY
}

pub(super) fn apply(
    mut project: crate::Project,
    orient: bool,
    arrange: (bool, bool, bool, Option<bool>),
) -> Result<crate::Project, SliceError> {
    if orient && !orient_supported(&project) {
        return Err(refusal("--orient"));
    }
    if arrange.0 && !arrange_supported(&project) {
        return Err(refusal("--arrange"));
    }
    if orient {
        crate::plater::apply_cli_orientation(&mut project, None)?;
    }
    if arrange.0 {
        project = crate::plater::arrange_cli_saved_project(project, arrange.2, arrange.3)?;
    }
    Ok(project)
}
