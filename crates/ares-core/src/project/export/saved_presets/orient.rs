use crate::SliceError;

/// Requested, disabled, rotations, multicolor plates, and Y-axis alignment.
pub(super) type ArrangeFlags = (bool, bool, bool, Option<bool>, Option<bool>);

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
    orient: Option<crate::OrientationDiagnostic<'_>>,
    arrange: ArrangeFlags,
    preparation: (
        &crate::options::flush_matrix::PreparationContext,
        &crate::ConfigOverrides,
    ),
) -> Result<crate::Project, SliceError> {
    if orient.is_some() && !orient_supported(&project) {
        return Err(refusal("--orient"));
    }
    if orient.is_some() {
        crate::plater::apply_cli_orientation(&mut project, None, orient)?;
    }
    if arrange.0 {
        project = crate::plater::arrange_cli_saved_project(
            project,
            (arrange.2, arrange.3, arrange.4),
            Some(preparation),
        )?;
    }
    Ok(project)
}
