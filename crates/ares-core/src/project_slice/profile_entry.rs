//! Selected-profile project loading and placement
//! (`OrcaSlicer.cpp:1624-1640,4376-4392`).

use super::{
    ProjectInput, ProjectSource,
    source::ProfileInput,
    state::{self, ProjectSliceState},
};
mod load_helpers;

use crate::{
    Project, SliceError,
    profiles::Placement,
    project::{SelectedProfile, assembly::AssemblyArrangeOptions},
};
pub(super) use load_helpers::cli_loaded_input;
pub(crate) use load_helpers::{
    arrange_cli_stl_for_profile, bed_center, center_profile_project, load_and_place,
    load_and_place_with_arrange_options, validate_profile_source,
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
    let selected = SelectedProfile {
        settings: profile.composed.settings(),
        profile_raw: profile.raw,
        filament_raws: profile.filament_raws,
        validate_post_process: project.validate_post_process,
        enable_timelapse: profile.enable_timelapse,
        load_names: profile.load_names,
        retained_refresh: profile.retained_refresh,
        full_fff_config: profile.full_fff_config,
    };
    let (mut loaded, preparation) = match project.input {
        super::ProjectInput::Assembly(assembly) => match &assembly.source {
            crate::project::assembly::AssemblySource::Archive(file) => {
                let (mut loaded, preparation) = Project::from_3mf_with_profiles(
                    (file.bytes, None),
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
            (upward_report, None, model.documents().bbl_family_3mf),
        ),
        super::ProjectInput::SavedModel(model, cli_bbl_3mf) => {
            load_helpers::saved_model(model, selected, project, upward_report, cli_bbl_3mf)
        }
        super::ProjectInput::Model(model) => model
            .with_stl_profiles(selected, project.overrides)
            .map(|(mut loaded, preparation)| {
                loaded.apply_plater_edits(project.edits);
                (loaded, preparation)
            }),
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
                (bytes, loaded),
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
    if profile.full_fff_config.is_some() {
        loaded.compose_as_full_fff_config();
    }
    Ok((loaded, preparation))
}

/// Loads with profiles and applies placement without slicing — the exact
/// load+placement prefix of `prepare_profile_slice`.
pub(crate) fn load_and_place_with_preparation(
    project: &ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    loaded: Option<Box<crate::project::LoadedProfileProject>>,
    (
        orient_before_placement,
        (allow_rotations, align_to_y_axis, avoid_extrusion_cali_region, allow_multicolor_oneplate),
    ): (bool, (bool, Option<bool>, bool, Option<bool>)),
) -> Result<
    (
        Project,
        crate::options::flush_matrix::PreparationContext,
        bool,
    ),
    SliceError,
> {
    let (mut loaded, preparation) =
        load_with_profile_preparation(project, profile, upward_report, loaded)?;
    let mut arranged_without_rotations = false;
    if orient_before_placement {
        crate::plater::apply_cli_orientation(&mut loaded, project.plate)?;
    }
    if profile.placement == Placement::Center {
        let bed = bed_center(&profile.composed.settings().printer.remaining.printable_area);
        loaded.center_instances_around_point(bed);
        loaded.drop_instances_to_ground();
    } else if profile.placement == Placement::Arrange
        && matches!(
            project.input,
            super::ProjectInput::ImportedStl(_) | super::ProjectInput::ImportedObj(_)
        )
    {
        let (arranged, without_rotations) = arrange_cli_stl_for_profile(
            loaded,
            &profile,
            AssemblyArrangeOptions {
                allow_rotations,
                align_to_y_axis,
                avoid_extrusion_cali_region,
                allow_multicolor_oneplate,
            },
            (&preparation, project.overrides),
        )?;
        loaded = arranged;
        arranged_without_rotations = without_rotations;
    }
    Ok((loaded, preparation, arranged_without_rotations))
}

/// Prepares the slice state for a selected-profile request: the loaded
/// project enters the ordinary plate-selection lifecycle, with the
/// requested placement applied first.
pub(super) fn prepare_profile_slice(
    project: &mut ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    (cli_manual_filament_check, reuse_shared, slicedata_load): (
        bool,
        bool,
        Option<&crate::SliceDataLoad>,
    ),
    cancel: &crate::CancelToken,
) -> Result<ProjectSliceState, SliceError> {
    cancel.check()?;
    let state::LoadedSlice {
        project: loaded,
        preparation,
        plate,
        arranged_without_rotations,
        fit_tower,
    } = load_profile_slice(project, profile, upward_report, (false, None, false))?;
    crate::downward::check_project(&loaded, project.plate, project.downward.take());
    state::prepare_loaded_project_slice_with_validation(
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
        },
        // The CLI prepares the loaded config before Print::apply (OrcaSlicer.cpp:3851-4023); the
        // plater applies full_fff_config as it holds it.
        profile
            .full_fff_config
            .is_none()
            .then_some((&preparation, project.overrides)),
        (cancel, reuse_shared, slicedata_load),
    )
}

pub(super) fn load_profile_slice(
    project: &mut ProjectSource<'_>,
    profile: ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    (allow_rotations, align_to_y_axis, ensure_on_bed): (bool, Option<bool>, bool),
) -> Result<state::LoadedSlice, SliceError> {
    let imported = project.loaded.take();
    let fit_tower = super::fit_tower::should_fit_tower(project, Some(profile.placement));
    let (mut loaded, mut preparation, placed_without_rotations) = load_and_place_with_preparation(
        project,
        profile,
        upward_report,
        imported,
        (false, (false, None, false, None)),
    )?;
    // OrcaSlicer.cpp:1926,1978: a non-Bambu 3MF loaded by the CLI is grounded
    // at load; Model.cpp:1896-1921 semantics ride the shared helper.
    let plain_cli_load = matches!(
        project.input,
        super::ProjectInput::ReplacementCliBytes {
            plain_load: true,
            ..
        }
    ) && !loaded.documents().bbl_family_3mf
        && project.input.has_embedded_3mf();
    if plain_cli_load {
        loaded.ensure_import_objects_on_bed();
    }
    if let Some(sync) = project.hub_ams {
        sync.apply(&mut loaded, &mut preparation)?;
    }
    if let Some(custom_gcodes) = project.custom_gcodes.clone() {
        loaded.replace_plate_custom_gcodes(custom_gcodes)?;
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
        )?;
    }
    if let Some(upward) = project.upward.take() {
        upward.commit()?;
    }
    if project.validate_config {
        loaded.settings().validate_loaded_config(
            &loaded.documents().project_settings_raw,
            project.validate_loaded_config,
        )?;
    }
    if project.skip_modified_gcodes {
        loaded.remove_custom_plate_gcodes();
    }
    if project.orient {
        crate::plater::apply_cli_orientation(&mut loaded, project.plate)?;
    }
    if let super::ProjectInput::ReplacementCliBytes {
        arrange,
        allow_rotations,
        ..
    } = project.input
        && !plain_cli_load
        && (matches!(arrange, crate::CliArrangeMode::Force) || project.input.duplicate_count() > 0)
        && let Some(plate) = project.plate.filter(|&plate| plate > 0)
    {
        let prep = Some((&preparation, project.overrides));
        loaded = crate::plater::arrange_cli_project_plate(
            loaded,
            plate,
            (allow_rotations, None, None),
            (
                project.input.duplicate_count(),
                project.input.skip_objects(),
            ),
            prep,
        )?;
    }
    let (mut loaded, arranged_without_rotations) = match project.input {
        super::ProjectInput::Assembly(assembly) => match &assembly.source {
            crate::project::assembly::AssemblySource::List(_, placement) => (
                crate::plater::place_cli_assembly_list(
                    loaded,
                    placement,
                    assembly.arrange_options,
                    (&preparation, project.overrides),
                )?,
                !placement.arranged.is_empty() && !assembly.arrange_options.allow_rotations,
            ),
            crate::project::assembly::AssemblySource::Model(_)
                if profile.placement == Placement::Arrange =>
            {
                let prep = (&preparation, project.overrides);
                crate::plater::arrange_cli_assembly(loaded, assembly.arrange_options, prep)?
            }
            _ => (loaded, false),
        },
        ProjectInput::SavedModel(..) if profile.placement == Placement::Arrange => (
            crate::plater::arrange_cli_saved_project(
                loaded,
                allow_rotations,
                None,
                Some((&preparation, project.overrides)),
            )?,
            false,
        ),
        ProjectInput::Model(_) if profile.placement == Placement::Arrange => {
            arrange_cli_stl_for_profile(
                loaded,
                &profile,
                AssemblyArrangeOptions {
                    allow_rotations,
                    align_to_y_axis,
                    ..AssemblyArrangeOptions::default()
                },
                (&preparation, project.overrides),
            )?
        }
        super::ProjectInput::ReplacementCliBytes {
            arrange,
            allow_rotations: plain_rotations,
            align_to_y_axis: plain_align,
            ..
        } if plain_cli_load && !arrange.disabled() => crate::plater::arrange_cli_plain_project(
            loaded,
            plain_rotations,
            plain_align,
            Some((&preparation, project.overrides)),
        )?,
        _ => (loaded, placed_without_rotations),
    };
    // OrcaSlicer.cpp:6272–6281 grounds the final pose before running slice actions.
    if ensure_on_bed
        || matches!(project.input, super::ProjectInput::ImportedStl(stl) if stl.cli_ensure_on_bed)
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
