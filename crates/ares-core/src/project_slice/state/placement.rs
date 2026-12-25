use super::super::{ProjectInput, ProjectSource};
use crate::{CliArrangeMode, Project, SliceError, options::ProcessPrintSequence, plater};

pub(super) fn saved_project<'a>(
    source: &'a ProjectSource<'_>,
) -> Option<&'a crate::project::LoadedProfileProject> {
    let ProjectInput::SavedCliBytes {
        placement: Some(_), ..
    } = source.input
    else {
        return None;
    };
    let loaded = source.loaded.as_deref()?;
    loaded.is_bbl_family_3mf().then_some(loaded)
}

fn clearance_values(project: &Project) -> [(&'static str, f64); 3] {
    let printer = &project.settings().printer.remaining;
    [
        (
            "extruder_clearance_height_to_rod",
            printer.extruder_clearance_height_to_rod.0,
        ),
        (
            "extruder_clearance_height_to_lid",
            printer.extruder_clearance_height_to_lid.0,
        ),
        (
            "extruder_clearance_radius",
            printer.extruder_clearance_radius.0,
        ),
    ]
}

// OrcaSlicer.cpp:1370,1911–1916 captures only present options, before preset and CLI overrides.
pub(super) fn saved_clearance(project: &Project) -> [f32; 3] {
    let raw = &project.documents().project_settings_raw;
    clearance_values(project).map(|(key, value)| {
        if raw.contains_key(key) {
            value as f32
        } else {
            0.0
        }
    })
}

fn needs_sequential_arrange(project: &Project, plate: u32, saved: [f32; 3]) -> bool {
    // OrcaSlicer.cpp:5297–5341 promotes the saved floats, even after --arrange 0.
    let changed = saved
        .into_iter()
        .zip(clearance_values(project))
        .any(|(old, (_, now))| old != 0.0 && f64::from(old) != now);
    changed
        && project
            .saved_plate_sequence(plate as usize - 1)
            .unwrap_or(project.settings().process.print.print_sequence)
            == ProcessPrintSequence::ByObject
}

type ArrangeContext<'a> = (
    Option<u32>,
    bool,
    Option<[f32; 3]>,
    Option<(
        &'a crate::options::flush_matrix::PreparationContext,
        &'a crate::ConfigOverrides,
    )>,
);

pub(super) fn arrange(
    project: Project,
    input: ProjectInput<'_>,
    (plate, refreshed, old_clearance, preparation): ArrangeContext<'_>,
) -> Result<(Project, bool), SliceError> {
    if !project.documents().bbl_family_3mf {
        match input {
            ProjectInput::SavedCliBytes {
                arrange,
                allow_rotations,
                align_to_y_axis,
                ..
            }
            | ProjectInput::ReplacementCliBytes {
                arrange,
                allow_rotations,
                align_to_y_axis,
                plain_load: true,
                ..
            } if !arrange.disabled() => {
                return plater::arrange_cli_plain_project(
                    project,
                    allow_rotations,
                    align_to_y_axis,
                    preparation,
                );
            }
            _ => {}
        }
        return Ok((project, false));
    }

    let (rotations, multicolor, align) = match input {
        ProjectInput::SavedCliBytes {
            arrange,
            allow_rotations,
            allow_multicolor_oneplate,
            align_to_y_axis,
            ..
        } if arrange.forced()
            || input.duplicate_count() > 0
            || plate
                .zip(old_clearance)
                .is_some_and(|(plate, saved)| needs_sequential_arrange(&project, plate, saved)) =>
        {
            (allow_rotations, allow_multicolor_oneplate, align_to_y_axis)
        }
        ProjectInput::ReplacementCliBytes {
            arrange,
            allow_rotations,
            align_to_y_axis,
            ..
        } if matches!(arrange, CliArrangeMode::Force) || input.duplicate_count() > 0 => {
            (allow_rotations, None, align_to_y_axis)
        }
        _ => return Ok((project, false)),
    };
    let force_arrange = match input {
        ProjectInput::SavedCliBytes { arrange, .. }
        | ProjectInput::ReplacementCliBytes { arrange, .. } => arrange.forced(),
        _ => false,
    };
    let (project, arranged) = match plate.filter(|&plate| plate > 0) {
        Some(plate) => {
            let (mut project, arranged) = plater::arrange_cli_project_plate(
                project,
                plate,
                (rotations, multicolor, align),
                (input.duplicate_count(), input.skip_objects()),
                (preparation, force_arrange),
            )?;
            project.cli_plate_placement = crate::project::CliPlatePlacement::Arranged;
            (project, arranged)
        }
        // OrcaSlicer.cpp:5688–5727,6011–6013,6089–6093: pack saved plates on the refreshed grid.
        None if refreshed || matches!(input, ProjectInput::SavedCliBytes { .. }) => (
            plater::arrange_cli_saved_project(project, rotations, multicolor, preparation)?,
            true,
        ),
        None => (project, true),
    };
    Ok((project, arranged && !rotations))
}
