use crate::{
    Project, SliceError,
    geometry::CoordinateScale,
    project::effective_config::{
        resolve_bounded_project_config, types::BoundedResolvedProjectConfig,
    },
};

mod applied;
mod entry;
mod manual_filament;
pub(crate) use manual_filament::used_slots;
mod mixed_filament;
mod placement;
pub(super) use placement::prints_by_object;
mod print_volume;
mod report;
mod validation;
pub(super) use entry::{prepare_project_plate, prepare_project_source};
pub(crate) use print_volume::{
    BedShape, Circle, ObjectState, PrintVolume, instance_partly_outside,
};
use report::ReportConfig;
pub(super) use validation::{PlateValidation, prepare_loaded_project_plate_with_validation};

use super::looped_intersections::LoopedPrintObject;

pub(super) struct ProjectSliceState {
    pub(super) project: Project,
    pub(super) resolved: BoundedResolvedProjectConfig,
    pub(super) config_block: Option<Vec<u8>>,
    pub(super) scale: CoordinateScale,
    pub(super) looped_objects: Vec<LoopedPrintObject>,
    pub(super) validation_warnings: Vec<crate::ValidationWarning>,
    pub(super) loaded: Option<super::slicedata::load::LoadedSlice>,
    report_config: ReportConfig,
}

type Preparation = crate::options::flush_matrix::PreparationContext;

pub(super) struct LoadedSlice {
    pub(super) project: Project,
    pub(super) plate: Option<u32>,
    pub(super) preparation: Preparation,
    pub(super) arranged_without_rotations: bool,
    pub(super) fit_tower: bool,
}

pub(super) fn load_project_source(
    mut source: super::ProjectSource<'_>,
    bed_reduction: Option<&dyn Fn([i32; 3], [i32; 3])>,
) -> Result<LoadedSlice, SliceError> {
    let fit_tower = super::fit_tower::should_fit_tower(
        &source,
        source.profile.as_ref().map(|profile| profile.placement),
    );
    let saved = placement::saved_project(&source);
    let old_bed = saved.map(crate::project::LoadedProfileProject::capture_cli_bed);
    let old_clearance = saved
        .filter(|_| source.plate.is_some_and(|id| id > 0))
        .map(|loaded| loaded.project().saved_clearance());
    let embedded_mixed_meta = source
        .loaded
        .as_deref()
        .and_then(crate::project::LoadedProfileProject::embedded_raw)
        .map(crate::project::embedded_mixed_metadata);
    let filename = source.filename;
    let (mut project, mut preparation) = source.input.load(
        source.overrides,
        source.refresh,
        source.system_catalog,
        (
            source.validate_post_process,
            source.skip_modified_gcodes,
            source.loaded,
            filename,
        ),
    )?;
    if !source.cli {
        preparation.mark_plater_flow_calc();
    }
    if let Some(report) = bed_reduction
        && let Some((old, new)) = project.pending_bed_reduction.take()
    {
        report(old, new);
    }
    if let Some(custom_gcodes) = source.custom_gcodes {
        project.replace_plate_custom_gcodes(custom_gcodes);
    }
    project.apply_plater_edits(source.edits);
    project.apply_purge_mode(source.edits.purge_mode);
    project.apply_nozzle_stats(source.edits.nozzle_stats.clone());
    project.replay_slot_options(&source.edits.slot_changes)?;
    if let Some(refresh) = source.refresh {
        refresh.place(&mut project);
    }
    // OrcaSlicer.cpp:1800–1809 checks the imported config, not the retained merge.
    if source.validate_post_process && !source.refresh.is_some_and(|refresh| refresh.is_native()) {
        super::validated::validate_post_process(&project)?;
    }
    // `OrcaSlicer.cpp:2653-2654`: the plain-3MF compatible-printers gate
    // fires after load and before parameter validation. It belongs to the
    // CLI main (`:2575-2620`); the plater's selection has no such check.
    // Read the embedded compatibility verdict captured with the loaded
    // settings (`OrcaSlicer.cpp:1820-1895,2955-2967`; `:4168` merges CLI
    // overrides into the raw settings only afterwards).
    if !matches!(source.input, super::ProjectInput::OptionStl { .. })
        && !source.refresh.is_some_and(|refresh| refresh.is_plater())
        && !project.documents().embedded_process_compatible
    {
        return Err(SliceError::ProcessNotCompatible);
    }
    // OrcaSlicer.cpp:3005 commits the report before validate(true):4272–4278.
    // Earlier load/post-process/compatibility failures do not reach this snapshot.
    if let Some(upward) = source.upward {
        upward.commit()?;
    }
    if source.cli_mixed_filament_checks {
        let filament_count = embedded_mixed_meta.map_or_else(
            || project.cli_filament_count(),
            |(filament_count, _)| filament_count,
        );
        crate::project::check_mixed_load(&project, filament_count)?;
    }
    if let Some(sync) = source.hub_ams {
        sync.apply(&mut project, &mut preparation)?;
    }
    if source.validate_config {
        project.settings().validate_loaded_config(
            &project.documents().project_settings_raw,
            source.validate_loaded_config,
        )?;
    }
    crate::project::reject_empty_crash_slicing_vectors(&project)?;
    use super::ProjectInput;
    let plain_cli_input = matches!(source.input, ProjectInput::SavedCliBytes { .. })
        || matches!(
            source.input,
            ProjectInput::ReplacementCliBytes {
                plain_load: true,
                ..
            }
        );
    if plain_cli_input && !project.documents().bbl_family_3mf {
        // OrcaSlicer.cpp:1926,1978,2042–2046: plain inputs load grounded and unscoped.
        source.plate = None;
        project.ensure_import_objects_on_bed();
        project.initialize_non_bbl_saved_cli_project_config();
    } else if matches!(
        source.input,
        ProjectInput::Bytes(_)
            | ProjectInput::ReplacementCliBytes { .. }
            | ProjectInput::SavedCliBytes { .. }
            | ProjectInput::ImportedThreeMf(_, crate::ThreeMfImportDecision::Project, _)
    ) || matches!(source.input, ProjectInput::Assembly(assembly) if assembly.archive().is_some())
    {
        let filament_count = project.cli_filament_count();
        project.initialize_cli_loaded_project_config(filament_count);
    }
    if source.skip_modified_gcodes {
        project.remove_custom_plate_gcodes();
    }
    // CLI::run translates once before transforms and any forced arrangement.
    let bed_changed = old_bed.is_some_and(|bed| bed.changed(&project));
    let old_clearance = old_clearance.filter(|_| !bed_changed);
    if let ProjectInput::SavedCliBytes { placement, .. } = source.input {
        let reduce = placement.and_then(|options| options.bed_reduction);
        let enable_timelapse = placement.is_some_and(|options| options.enable_timelapse);
        project.prepare_cli_flush_matrix(&preparation, source.overrides)?;
        project = project.recenter_cli_once(source.plate, enable_timelapse)?;
        if let Some(report) = reduce
            && let Some((old, new)) = project.pending_bed_reduction.take()
        {
            report(old, new);
        }
    }
    crate::downward::check_project(&project, source.plate, source.downward.take());
    source.input.admit_repetitions(source.plate)?;
    if !source.transforms.is_empty() {
        project.apply_cli_saved_transforms(source.plate, &source.transforms)?;
    }
    if source.orient {
        crate::plater::apply_cli_orientation(
            &mut project,
            source.plate,
            source.orientation_diagnostic,
        )?;
    }
    let (mut project, arranged_without_rotations) = placement::arrange(
        project,
        source.input,
        (
            source.plate,
            source.refresh.is_some(),
            old_clearance,
            Some((&preparation, source.overrides)),
        ),
    )?;
    if let ProjectInput::SavedCliBytes {
        ensure_on_bed: true,
        ..
    } = source.input
    {
        // OrcaSlicer.cpp:6272–6281 grounds every object after arranging.
        project.ensure_import_objects_on_bed();
    }
    Ok(LoadedSlice {
        project,
        preparation,
        plate: source.plate,
        arranged_without_rotations,
        fit_tower,
    })
}

pub(crate) struct AppliedPlate {
    project: Project,
    resolved: BoundedResolvedProjectConfig,
    validation_warnings: Vec<crate::ValidationWarning>,
    placement: crate::plater::PlacementNotices,
    report_config: ReportConfig,
    blocking_error: Option<SliceError>,
}

impl AppliedPlate {
    pub(crate) fn validation_outcome(&self) -> crate::plater::PlateValidationOutcome {
        crate::plater::PlateValidationOutcome {
            warnings: self.validation_warnings.clone(),
            placement: self.placement.clone(),
        }
    }
}

pub(super) fn apply_plate(
    mut project: Project,
    (selected_printer, slicedata_load, scene): (
        Option<&str>,
        super::slicedata::load::SliceDataAccess<'_>,
        Option<&Project>,
    ),
    validation: PlateValidation,
    preparation: Option<(&Preparation, &crate::ConfigOverrides)>,
    after_volume_checks: impl FnOnce(&Project),
) -> Result<AppliedPlate, SliceError> {
    let mut after_volume_checks = Some(after_volume_checks);
    let plate_id = project.first_plate_id();
    let placement_checks = validation.placement_checks;
    let mut early_triangle_count = None;
    if !placement_checks {
        // `OrcaSlicer.cpp:6562-6573`: unconditional — if no model-part instance
        // is fully inside the plate's print volume, reject with the upstream
        // -50 family (`Model.cpp:839–852`). Only this pre-apply check uses arrange provenance.
        print_volume::check_volume_gate(&mut project, &validation)?;
        early_triangle_count = Some(print_volume::check_instances(
            &mut project,
            validation.max_triangle_count,
            &validation.skip_objects,
        )?);
    }
    let sliced_count = if project.cli_repetitions_arranged {
        project.cli_sliced_count
    } else {
        validation.sliced_count
    };
    if validation.fresh_plate_map_mode {
        project.apply_fresh_plate_map_mode();
    }
    let loaded_default_volume_types = project
        .settings()
        .printer
        .remaining
        .default_nozzle_volume_type
        .0
        .clone();
    let base_report_config = early_triangle_count
        .map(|triangle_count| ReportConfig::from_project(&project, triangle_count, sliced_count));
    project.apply_assembly_plate_settings(preparation.map(|(_, overrides)| overrides))?;
    let new_extruder_count = preparation.map_or_else(
        || project.settings().project.print.nozzle_diameter.0.len(),
        |(context, _)| context.extruder_count(project.settings()),
    );
    if let Some((_, overrides)) = preparation {
        if validation.cli {
            project.reapply_plate_cli_overrides(overrides)?;
        }
        project.apply_cli_filament_maps(overrides, new_extruder_count)?;
        project.normalize_cli_nozzle_volume_types(
            overrides,
            new_extruder_count,
            &loaded_default_volume_types,
        )?;
    }
    if validation.cli_mixed_filament_checks {
        mixed_filament::check_plate(&project, plate_id)?;
    }
    if validation.cli_manual_filament_check {
        manual_filament::check(&project, new_extruder_count)?;
    }
    if !placement_checks {
        (after_volume_checks.take().expect("volume callback"))(&project);
    }
    if !validation.cli {
        project.clamp_filament_selectors();
    }
    let resolved = match preparation {
        Some((context, overrides)) => crate::project::effective_config::phases::resolve_bounded_project_config_with_preparation(&project, context, overrides)?,
        None => resolve_bounded_project_config(&project)?,
    };
    super::belt::admit(&project, &resolved)?;
    let (placement, report_config) = if placement_checks {
        let placement =
            crate::plater::validate_placement(scene.unwrap_or(&project), &project, &resolved)?;
        let checked = (|| -> Result<usize, SliceError> {
            print_volume::check_volume_gate_with_settings(
                &mut project,
                &validation,
                &resolved.views.full,
            )?;
            print_volume::check_instances(
                &mut project,
                validation.max_triangle_count,
                &validation.skip_objects,
            )
        })();
        match checked {
            Ok(triangle_count) => {
                (after_volume_checks.take().expect("volume callback"))(&project);
                (
                    placement,
                    ReportConfig::from_project(&project, triangle_count, sliced_count),
                )
            }
            Err(error)
                if placement.object_clashed.is_some()
                    && matches!(
                        error,
                        SliceError::PartlyOutside(_) | SliceError::EmptyVolumeBeforeApply
                    ) =>
            {
                return Ok(AppliedPlate {
                    report_config: ReportConfig::from_project(&project, 0, sliced_count),
                    project,
                    resolved,
                    validation_warnings: Vec::new(),
                    placement,
                    blocking_error: Some(error),
                });
            }
            Err(error) => return Err(error),
        }
    } else {
        (
            crate::plater::PlacementNotices::default(),
            base_report_config.expect("non-placement volume checks ran"),
        )
    };
    // OrcaSlicer.cpp:6564-6573: an empty plate is rejected before Print::validate
    // (the after-validate check at 7047-7055 remains as well).
    if resolved
        .objects
        .iter()
        .all(|object| object.print_objects.is_empty())
    {
        return Err(SliceError::NoSuitableObjects(
            SliceError::EMPTY_PLATE_REASON.to_owned(),
        ));
    }
    let validation_result = if validation.print {
        crate::print::validate::validate_applied_project(
            &project,
            &resolved,
            plate_id,
            selected_printer,
            validation.allow_mix_temp,
        )
    } else {
        Ok(Vec::new())
    };
    let validation_warnings = match validation_result {
        Ok(warnings) => warnings,
        Err(error) => {
            return Err(error.with_validation_placement(placement.clone()));
        }
    };
    if let Some(message) = placement.imex_error.clone() {
        return Err(crate::print::validate::placement_validation_error(
            &resolved.views.full,
            plate_id,
            message,
        )
        .with_validation_placement(placement));
    }
    crate::project::reject_empty_slicing_vectors(&project)?;
    // OrcaSlicer.cpp:7047–7055 checks `Print::empty()` after apply and
    // validation, including in the all-plates precheck. Volume membership
    // alone can count an instance whose build item is not printable.
    if resolved
        .objects
        .iter()
        .all(|object| object.print_objects.is_empty())
    {
        return Err(SliceError::NoSuitableObjects(
            SliceError::EMPTY_PLATE_REASON.to_owned(),
        ));
    }
    super::slicedata::load::admit_plate(&project, &resolved, slicedata_load)?;
    Ok(AppliedPlate {
        project,
        resolved,
        validation_warnings,
        placement,
        report_config,
        blocking_error: None,
    })
}
