use crate::{SliceError, Transform3d};

pub(super) fn refusal(option: &str) -> SliceError {
    SliceError::InvalidInput(format!("unsupported 3MF export option {option}"))
}

fn one_filament(project: &crate::Project) -> bool {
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
    single_parts && one_filament(project)
}

/// Arrange additionally needs the writer to emit the arranged (rotated)
/// instance transforms, which its per-object admission requires identity
/// volume transforms for (`saved/transform.rs`): exact identity for
/// single-volume objects, identity linear parts otherwise.
pub(super) fn arrange_supported(project: &crate::Project) -> bool {
    if project.plates().len() != 1 || project.objects().is_empty() {
        return false;
    }
    let shapes = project.objects().iter().all(|object| {
        !object.instances().is_empty()
            && !object.volumes().is_empty()
            && object
                .volumes()
                .iter()
                .all(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
            && volume_identity(object)
    });
    shapes && one_filament(project)
}

fn volume_identity(object: &crate::ProjectObject) -> bool {
    if object.volumes().len() == 1 {
        let volume = &object.volumes()[0];
        volume.transform() == Transform3d::IDENTITY
            && volume.source_transform() == Transform3d::IDENTITY
    } else {
        object.volumes().iter().all(|volume| {
            volume.transform().without_translation() == Transform3d::IDENTITY
                && volume.source_transform().without_translation() == Transform3d::IDENTITY
        })
    }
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
