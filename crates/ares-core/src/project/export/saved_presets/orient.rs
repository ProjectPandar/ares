use crate::SliceError;

use super::super::SavedPlate;

pub(super) fn refusal(option: &str) -> SliceError {
    SliceError::InvalidInput(format!("unsupported 3MF export option {option}"))
}

/// Orient admits every object at the upstream loop
/// (`OrcaSlicer.cpp:5270-5283`) without inspecting filament, volume count or
/// type: nonempty objects, each with at least one instance.
/// The saved writer refuses empty volumes after orientation.
pub(super) fn orient_supported(project: &crate::Project) -> bool {
    !project.objects().is_empty()
        && project
            .objects()
            .iter()
            .all(|object| !object.instances().is_empty() && !object.volumes().is_empty())
}

pub(super) fn apply(
    mut project: crate::Project,
    orient: bool,
    arrange: (bool, bool, bool, Option<bool>),
    preparation: (
        &crate::options::flush_matrix::PreparationContext,
        &crate::ConfigOverrides,
    ),
) -> Result<(crate::Project, Option<Vec<SavedPlate>>), SliceError> {
    if orient && !orient_supported(&project) {
        return Err(refusal("--orient"));
    }
    let saved_plates = if orient && !arrange.0 {
        super::plates::saved_plates(&project)
    } else {
        None
    };
    if orient {
        crate::plater::apply_cli_orientation(&mut project, None)?;
    }
    if arrange.0 {
        project = crate::plater::arrange_cli_saved_project(
            project,
            arrange.2,
            arrange.3,
            Some(preparation),
        )?;
    }
    Ok((project, saved_plates))
}
