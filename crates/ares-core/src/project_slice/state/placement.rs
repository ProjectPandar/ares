use super::super::ProjectInput;
use crate::{CliArrangeMode, Project, SliceError, plater};

pub(super) fn arrange(
    project: Project,
    input: ProjectInput<'_>,
    plate: Option<u32>,
    refreshed: bool,
) -> Result<(Project, bool), SliceError> {
    if !project.documents().bbl_family_3mf {
        if let ProjectInput::SavedCliBytes {
            arrange,
            allow_rotations,
            align_to_y_axis,
            ..
        } = input
            && !arrange.disabled()
        {
            return plater::arrange_cli_plain_project(project, allow_rotations, align_to_y_axis);
        }
        return Ok((project, false));
    }

    let (rotations, multicolor, align) = match input {
        ProjectInput::SavedCliBytes {
            arrange: CliArrangeMode::Force,
            allow_rotations,
            allow_multicolor_oneplate,
            align_to_y_axis,
            ..
        } => (allow_rotations, allow_multicolor_oneplate, align_to_y_axis),
        ProjectInput::ReplacementCliBytes {
            arrange: CliArrangeMode::Force,
            allow_rotations,
            align_to_y_axis,
            ..
        } => (allow_rotations, None, align_to_y_axis),
        _ => return Ok((project, false)),
    };
    let project = match plate.filter(|&plate| plate > 0) {
        Some(plate) => {
            plater::arrange_cli_project_plate(project, plate, rotations, multicolor, align)?
        }
        // OrcaSlicer.cpp:5688–5727,6011–6013,6089–6093: pack saved plates on the refreshed grid.
        None if refreshed || matches!(input, ProjectInput::SavedCliBytes { .. }) => {
            plater::arrange_cli_saved_project(project, rotations, multicolor)?
        }
        None => project,
    };
    Ok((project, false))
}
