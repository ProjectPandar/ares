use crate::SliceError;

pub(super) fn refusal() -> SliceError {
    SliceError::InvalidInput("unsupported 3MF export option --orient".to_owned())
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
