//! Selected-profile project loading and placement
//! (`OrcaSlicer.cpp:1624-1640,4376-4392`).

use super::{
    ProjectInput, ProjectSource,
    source::ProfileInput,
    state::{self, ProjectSliceState},
};
mod load_helpers;

use crate::{Project, SliceError, profiles::Placement, project::SelectedProfile};
pub(crate) use load_helpers::cli_loaded_input;
pub(crate) use load_helpers::{
    bed_center, center_profile_project, load_and_place, load_and_place_export_models,
    load_and_place_with_arrange_options, load_and_place_with_preparation, validate_profile_source,
};

/// Loads the model with the selected profiles applied: `.3mf` inputs load
/// model and embedded config; other inputs stay on the STL import path.
pub(super) fn load_with_profile(
    project: &ProjectSource<'_>,
    profile: ProfileInput<'_>,
) -> Result<Project, SliceError> {
    load_with_profile_preparation(project, profile, None, None).map(|(loaded, _)| loaded)
}

pub(super) fn load_with_profile_preparation(
    project: &ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    loaded: Option<Box<crate::project::LoadedProfileProject>>,
) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
    let (mut loaded, preparation) =
        load_with_profile_preparation_raw(project, profile, upward_report, loaded)?;
    if !project.transforms.is_empty() {
        crate::apply_cli_transforms(&mut loaded, &project.transforms)?;
    }
    Ok((loaded, preparation))
}

pub(super) fn load_with_profile_preparation_raw(
    project: &ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    loaded: Option<Box<crate::project::LoadedProfileProject>>,
) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
    let selected = SelectedProfile {
        settings: profile.composed.settings(),
        profile_raw: profile.raw,
        filament_raws: profile.filament_raws,
        validate_post_process: project.validate_post_process,
        enable_timelapse: profile.enable_timelapse,
        load_names: profile.load_names,
        retained_refresh: profile.retained_refresh,
        full_fff_config: profile.full_fff_config,
        default_bed_type: profile.default_bed_type,
        process_sets_bed_type: profile.process_sets_bed_type,
    };
    let (mut loaded, mut preparation) = match project.input {
        super::ProjectInput::Assembly(assembly) => match &assembly.source {
            crate::project::assembly::AssemblySource::Archive(file) => {
                let (mut loaded, preparation) = Project::from_3mf_with_profiles(
                    (file.bytes, file.path, None),
                    selected,
                    project.overrides,
                    (None, project.edits),
                    upward_report,
                )?;
                loaded.assemble_loaded_archive()?;
                Ok((loaded, preparation))
            }
            crate::project::assembly::AssemblySource::Model(model)
            | crate::project::assembly::AssemblySource::List(model, _) => {
                let (mut loaded, preparation) =
                    model.with_stl_profiles(selected, project.overrides)?;
                if profile.placement != Placement::Arrange
                    && matches!(
                        assembly.source,
                        crate::project::assembly::AssemblySource::Model(_)
                    )
                {
                    loaded.place_fixed_assembly_plates(&[]);
                }
                Ok((loaded, preparation))
            }
        },
        super::ProjectInput::OptionStl { .. } => {
            unreachable!("not a selected-profile input")
        }
        ProjectInput::ImportedThreeMf(model, ..) => Project::with_3mf_profiles(
            model.prepare_import_slice(&crate::ConfigOverrides::default())?,
            selected,
            project.overrides,
            (project.plate, project.edits),
            (upward_report, None),
        ),
        super::ProjectInput::SavedModel(model) => {
            load_helpers::saved_model(model, selected, project, upward_report)
        }
        super::ProjectInput::Model(model, _) => model
            .with_stl_profiles(selected, project.overrides)
            .map(|(mut loaded, preparation)| {
                loaded.apply_plater_edits(project.edits);
                (loaded, preparation)
            }),
        super::ProjectInput::LoadedModel(loaded, decisions) => {
            let (project, preparation) = loaded
                .project
                .with_stl_profiles(selected, project.overrides)?;
            let orientation = project.settings().printer.remaining.preferred_orientation.0;
            let bed = super::bed_center(&project.settings().printer.remaining.printable_area);
            let project = crate::finish_model_file(
                crate::LoadedModelFile {
                    project,
                    info: loaded.info().clone(),
                },
                decisions,
                orientation,
                bed,
            )?;
            Ok((project, preparation))
        }
        super::ProjectInput::ImportedObj(volume) => {
            Project::from_obj_with_profiles(volume, selected, project.overrides)
        }
        super::ProjectInput::ImportedStl(imported) => {
            Project::from_imported_stl_with_profiles(imported, selected, project.overrides).map(
                |(mut loaded, preparation)| {
                    loaded.apply_plater_edits(project.edits);
                    (loaded, preparation)
                },
            )
        }
        super::ProjectInput::Bytes(bytes)
        | super::ProjectInput::ReplacementCliBytes { bytes, .. }
        | super::ProjectInput::SavedCliBytes { bytes, .. }
            if crate::InputFormat::detect(bytes) == crate::InputFormat::ThreeMf =>
        {
            Project::from_3mf_with_profiles(
                (bytes, project.filename, loaded),
                selected,
                project.overrides,
                (project.plate, project.edits),
                upward_report,
            )
        }
        super::ProjectInput::Bytes(bytes)
        | super::ProjectInput::ReplacementCliBytes { bytes, .. }
        | super::ProjectInput::SavedCliBytes { bytes, .. } => {
            let imported = match crate::InputFormat::detect(bytes) {
                crate::InputFormat::Step => Project::from_step_with_profiles(
                    bytes,
                    profile.filename,
                    crate::CadImportOptions::default(),
                    selected,
                    project.overrides,
                ),
                _ => Project::from_stl_with_profiles(
                    bytes,
                    profile.filename,
                    selected,
                    project.overrides,
                ),
            };
            imported.map(|(mut loaded, preparation)| {
                loaded.apply_plater_edits(project.edits);
                (loaded, preparation)
            })
        }
    }?;
    loaded.apply_purge_mode(project.edits.purge_mode);
    loaded.apply_nozzle_stats(project.edits.nozzle_stats.clone());
    loaded.replay_slot_options(&project.edits.slot_changes)?;
    if !project.edits.slot_changes.is_empty() && loaded.documents().bbl_family_3mf {
        preparation.refresh_current(
            &loaded.documents().project_settings_raw,
            loaded.settings().project.print.nozzle_diameter.0.len(),
        )?;
    }
    if profile.full_fff_config.is_some() {
        loaded.compose_as_full_fff_config();
    }
    let plain_load = matches!(
        project.input,
        super::ProjectInput::ReplacementCliBytes {
            plain_load: true,
            ..
        }
    );
    let plain_input =
        plain_load || matches!(project.input, super::ProjectInput::SavedCliBytes { .. });
    let ground_cli_load = plain_input && !loaded.documents().bbl_family_3mf;
    if ground_cli_load {
        loaded.ensure_import_objects_on_bed();
    }
    Ok((loaded, preparation))
}

/// Prepares the slice state for a selected-profile request: the loaded
/// project enters the ordinary plate-selection lifecycle, with the
/// requested placement applied first.
pub(super) fn prepare_profile_slice(
    project: &mut ProjectSource<'_>,
    profile: ProfileInput<'_>,
    cli_manual_filament_check: bool,
    context: &mut crate::SlicerContext<'_>,
    report: Option<&mut crate::SlicedPlate>,
) -> Result<ProjectSliceState, SliceError> {
    let cancel = context.cancel_token();
    let reuse_shared = context.reuses_shared_clone_geometry();
    let applied =
        prepare_profile_plate(project, profile, cli_manual_filament_check, context, report)?;
    applied.prepare(&cancel, reuse_shared)
}

pub(super) fn prepare_profile_plate(
    project: &mut ProjectSource<'_>,
    profile: ProfileInput<'_>,
    cli_manual_filament_check: bool,
    context: &mut crate::SlicerContext<'_>,
    mut report: Option<&mut crate::SlicedPlate>,
) -> Result<state::AppliedPlate, SliceError> {
    let cancel = context.cancel_token();
    cancel.check()?;
    let state::LoadedSlice {
        project: mut loaded,
        preparation,
        plate,
        arranged_without_rotations,
        fit_tower,
    } = load_profile_slice(
        project,
        profile,
        report
            .as_deref_mut()
            .map(|report| &mut report.upward_machines),
        (false, None, false),
        (
            context.cli_bed_reduction(),
            context.saved_project_diagnostic_callback(),
            context.cli_plate_selection,
        ),
    )?;
    let cli_precheck = context.cli_precheck_enabled();
    if let Some(report) = context.cli_bed_reduction()
        && let Some((old, new)) = loaded.pending_bed_reduction.take()
    {
        report(old, new);
    }
    crate::downward::check_project(&loaded, project.plate, project.downward.take());
    let saved_callback = context.saved_project_diagnostic_callback();
    state::prepare_loaded_project_plate_with_validation(
        (loaded, fit_tower),
        (plate, Some(profile.printer_name())),
        state::PlateValidation {
            print: project.validate_print,
            cli: profile.full_fff_config.is_none(),
            cli_mixed_filament_checks: project.cli_mixed_filament_checks,
            max_triangle_count: project.max_triangle_count,
            allow_mix_temp: project.allow_mix_temp,
            cli_manual_filament_check,
            fresh_plate_map_mode: project.uses_fresh_plate_map_mode(),
            skip_fresh_stl: project.input.skip_fresh_stl(),
            skip_objects: project.input.skip_objects().to_vec(),
            sliced_count: project.input.sliced_count(),
            arranged_without_rotations,
            cli_precheck,
            cli_selected_import: profile.full_fff_config.is_none()
                && plate.is_some_and(|plate| plate > 0),
            placement_checks: context.gui_toolpath_outside_ok,
        },
        // The CLI prepares the loaded config before Print::apply (OrcaSlicer.cpp:3851-4023); the
        // plater applies full_fff_config as it holds it.
        (
            profile
                .full_fff_config
                .is_none()
                .then_some((&preparation, project.overrides)),
            report,
        ),
        (
            &cancel,
            super::slicedata::load::SliceDataAccess {
                load: context.slicedata_load.as_mut(),
                fallback: context.cli_slicedata_fallback,
            },
            saved_callback,
        ),
    )
}

pub(super) fn load_profile_slice(
    project: &mut ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    (allow_rotations, align_to_y_axis, ensure_on_bed): (bool, Option<bool>, bool),
    callbacks: super::saved_diagnostics::LoadCallbacks<'_>,
) -> Result<state::LoadedSlice, SliceError> {
    let (bed_reduction, saved_diagnostic, cli_plate_selection) = callbacks;
    let imported = project.loaded.take();
    let fit_tower = super::fit_tower::should_fit_tower(project, Some(profile.placement));
    let orient_in_load = project.orient;
    let (mut loaded, mut preparation) =
        load_with_profile_preparation_raw(project, profile, upward_report, imported)?;
    let plain_cli_input = matches!(
        project.input,
        super::ProjectInput::ReplacementCliBytes {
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
        super::compatibility::reject_incompatible_load_settings(
            &loaded.documents().project_settings_raw,
            names,
            profile.raw,
            false,
            &[],
        )?;
    }
    if profile.full_fff_config.is_none() {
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
    let saved_project_input = bbl_family || loaded.has_plate_records;
    let defer_bed = saved_project_input && saved_diagnostic.is_some();
    if !defer_bed
        && let Some(report) = bed_reduction
        && let Some((old, new)) = loaded.pending_bed_reduction.take()
    {
        report(old, new);
    }
    if project.validate_config {
        if profile.load_names.is_some() && !project.input.has_embedded_3mf() {
            super::preset_stages::check_flush_support_count(&loaded, project.overrides)?;
        }
        loaded.settings().validate_loaded_config(
            &loaded.documents().project_settings_raw,
            project.validate_loaded_config,
        )?;
    }
    if project.skip_modified_gcodes {
        let removed = loaded.remove_custom_plate_gcodes();
        super::saved_diagnostics::record_removed_custom_gcodes(
            &mut loaded,
            removed,
            saved_project_input,
        );
    }
    if saved_project_input {
        super::saved_diagnostics::push_load_events(&mut loaded, &preparation, project.overrides);
    }
    if project.stop_after_validation {
        return Err(SliceError::CliValidationComplete);
    }
    crate::downward::check_project(&loaded, project.plate, project.downward.take());
    if !project.transforms.is_empty()
        && let Err(error) =
            loaded.apply_cli_saved_transforms_checked(project.plate, &project.transforms)
    {
        super::saved_diagnostics::flush_pending(&mut loaded, saved_diagnostic);
        return Err(error);
    }
    if !project
        .transforms
        .iter()
        .any(|transform| matches!(transform, crate::CliSavedProjectTransform::Repetitions(_)))
        && let Err(error) = project.input.admit_repetitions(&loaded, project.plate)
    {
        super::saved_diagnostics::flush_pending(&mut loaded, saved_diagnostic);
        return Err(error);
    }
    let plate = match loaded.resolve_cli_plate_selection(cli_plate_selection, project.plate) {
        Ok(plate) => plate,
        Err(error) => {
            super::saved_diagnostics::flush_pending(&mut loaded, saved_diagnostic);
            return Err(error);
        }
    };
    project.plate = plate;
    let (loaded, placed_without_rotations) = load_helpers::place_with_preparation(
        loaded,
        &preparation,
        project,
        profile,
        (
            (orient_in_load, false),
            (allow_rotations, align_to_y_axis, false, None),
        ),
    )?;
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
    super::saved_diagnostics::flush(&mut loaded, saved_diagnostic);
    // OrcaSlicer.cpp:6272–6281 grounds the final pose before running slice actions.
    if ensure_on_bed
        || matches!(project.input, super::ProjectInput::ImportedStl(stl) if stl.cli_ensure_on_bed)
        || matches!(
            project.input,
            super::ProjectInput::ReplacementCliBytes {
                ensure_on_bed: true,
                ..
            } | super::ProjectInput::SavedCliBytes {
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
