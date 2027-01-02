use super::super::{
    source::ProfileInput,
    state::{self},
};
use super::{ProjectInput, ProjectSource, load_helpers, load_with_profile_preparation_raw};
use crate::{Project, SliceError};

pub(crate) fn load_profile_slice(
    project: &mut ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    (allow_rotations, align_to_y_axis, ensure_on_bed): (bool, Option<bool>, bool),
    callbacks: super::super::saved_diagnostics::LoadCallbacks<'_>,
) -> Result<state::LoadedSlice, SliceError> {
    let (bed_reduction, saved_diagnostic, cli_plate_selection) = callbacks;
    let imported = project.loaded.take();
    let fit_tower = super::super::fit_tower::should_fit_tower(project, Some(profile.placement));
    let orient_in_load = project.orient;
    let (mut loaded, mut preparation) =
        load_with_profile_preparation_raw(project, profile, upward_report, imported)?;
    let plain_cli_input = matches!(
        project.input,
        ProjectInput::ReplacementCliBytes {
            plain_load: true,
            ..
        }
    ) && project.input.has_embedded_3mf();
    let bbl_family = loaded.documents().bbl_family_3mf;
    if plain_cli_input && !bbl_family {
        project.plate = None;
    }
    if let Some(sync) = project.hub_ams {
        sync.apply(&mut loaded, &mut preparation)?;
    }
    if let Some(custom_gcodes) = project.custom_gcodes.clone() {
        loaded.replace_plate_custom_gcodes(custom_gcodes);
    }
    // `OrcaSlicer.cpp:2575-2620,:2653-2654`: the compatible-printers
    // gate fires after load and before parameter validation —
    // loaded-names adjudication for the `--load-settings` composite
    // (branches 1-2); the catalog/profile entry has no CLI file loop
    // (its adjudication semantics are a deferred slice — no gate).
    if let Some(names) = profile.load_names
        && !project.input.has_embedded_3mf()
    {
        super::super::compatibility::reject_incompatible_load_settings(
            &loaded.documents().project_settings_raw,
            names,
            profile.raw,
            false,
            &[],
        )?;
    }
    if project.cli && profile.full_fff_config.is_none() {
        // OrcaSlicer.cpp:3851-4023 checks the palette before anything is arranged or sliced.
        crate::project::effective_config::prepared_source(
            &loaded,
            &preparation,
            project.overrides,
        )?;
    }
    if let Some(upward) = project.upward.take() {
        upward.commit()?;
    }
    let saved_project_input = bbl_family || loaded.has_plate_records || plain_cli_input;
    let defer_bed = saved_project_input && saved_diagnostic.is_some();
    if !defer_bed
        && let Some(report) = bed_reduction
        && let Some((old, new)) = loaded.pending_bed_reduction.take()
    {
        report(old, new);
    }
    if project.validate_config {
        if profile.load_names.is_some() && !project.input.has_embedded_3mf() {
            super::super::preset_stages::check_flush_support_count(&loaded, project.overrides)?;
        }
        loaded.settings().validate_loaded_config(
            &loaded.documents().project_settings_raw,
            project.validate_loaded_config,
        )?;
    }
    if project.skip_modified_gcodes {
        let removed = loaded.remove_custom_plate_gcodes();
        super::super::saved_diagnostics::record_removed_custom_gcodes(
            &mut loaded,
            removed,
            saved_project_input,
        );
    }
    if saved_project_input {
        super::super::saved_diagnostics::push_load_events(
            &mut loaded,
            &preparation,
            project.overrides,
        );
    }
    if project.stop_after_validation {
        return Err(SliceError::CliValidationComplete);
    }
    crate::downward::check_project(&loaded, project.plate, project.downward.take());
    if !project.transforms.is_empty()
        && let Err(error) =
            loaded.apply_cli_saved_transforms_checked(project.plate, &project.transforms)
    {
        super::super::saved_diagnostics::flush_pending(&mut loaded, saved_diagnostic);
        return Err(error);
    }
    if !project
        .transforms
        .iter()
        .any(|transform| matches!(transform, crate::CliSavedProjectTransform::Repetitions(_)))
        && let Err(error) = project.input.admit_repetitions(&loaded, project.plate)
    {
        super::super::saved_diagnostics::flush_pending(&mut loaded, saved_diagnostic);
        return Err(error);
    }
    let (mut loaded, placed_without_rotations) = load_helpers::place_with_preparation(
        loaded,
        &preparation,
        project,
        profile,
        (
            (orient_in_load, false),
            (allow_rotations, align_to_y_axis, false, None),
        ),
    )?;
    let plate = match loaded.resolve_cli_plate_selection(cli_plate_selection, project.plate) {
        Ok(plate) => plate,
        Err(error) => {
            super::super::saved_diagnostics::flush_pending(&mut loaded, saved_diagnostic);
            return Err(error);
        }
    };
    project.plate = plate;
    let (mut loaded, arranged_without_rotations) = load_helpers::arrange_profile_loaded(
        loaded,
        project,
        &profile,
        &preparation,
        (
            allow_rotations,
            align_to_y_axis,
            plain_cli_input,
            bbl_family,
            placed_without_rotations,
        ),
    )?;
    super::super::saved_diagnostics::flush(&mut loaded, saved_diagnostic);
    // OrcaSlicer.cpp:6272–6281 grounds the final pose before running slice actions.
    if ensure_on_bed
        || matches!(project.input, ProjectInput::ImportedStl(stl) if stl.cli_ensure_on_bed)
        || matches!(
            project.input,
            ProjectInput::ReplacementCliBytes {
                ensure_on_bed: true,
                ..
            } | ProjectInput::SavedCliBytes {
                ensure_on_bed: true,
                ..
            }
        )
    {
        loaded.ensure_import_objects_on_bed();
    }
    Ok(state::LoadedSlice {
        project: loaded,
        plate: project.plate,
        preparation,
        arranged_without_rotations,
        fit_tower,
    })
}

/// Loads and places an assembly-list project for CLI STL export (`OrcaSlicer.cpp:5375-5606,6364`).
pub(crate) fn load_assembly_project_for_export(
    mut source: ProjectSource<'_>,
) -> Result<Project, SliceError> {
    let profile = source
        .profile
        .take()
        .ok_or_else(|| SliceError::InvalidInput("missing export profile".into()))?;
    load_profile_slice(
        &mut source,
        profile,
        None,
        (false, None, false),
        (None, None, None),
    )
    .map(|s| s.project)
}
