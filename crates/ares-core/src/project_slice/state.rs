use crate::{
    Project, SliceError,
    geometry::CoordinateScale,
    options::write_config_block,
    project::effective_config::{
        resolve_bounded_project_config, types::BoundedResolvedProjectConfig,
    },
};

mod entry;
mod manual_filament;
mod mixed_filament;
mod placement;
pub(super) use placement::prints_by_object;
mod print_volume;
mod report;
mod validation;
pub(super) use entry::prepare_project_source;
pub(crate) use print_volume::{BedShape, Circle, PrintVolume, instance_partly_outside};
use report::ReportConfig;
pub(super) use validation::{PlateValidation, prepare_loaded_project_slice_with_validation};

use super::{
    planning::plan_project,
    raw_intersections::{prepare_projected_objects, slice_projected_objects},
};

pub(crate) use entry::LoadedSlice;
pub(crate) use entry::ProjectSliceState;

type Preparation = crate::options::flush_matrix::PreparationContext;

pub(super) fn load_project_source(
    mut source: super::ProjectSource<'_>,
    bed_reduction: Option<&dyn Fn([i32; 3], [i32; 3])>,
    saved_diagnostic: Option<&dyn Fn(crate::SavedProjectDiagnostic)>,
) -> Result<LoadedSlice, SliceError> {
    let fit_tower = super::fit_tower::should_fit_tower(
        &source,
        source.profile.as_ref().map(|profile| profile.placement),
    );
    let saved = placement::saved_project(&source);
    let saved_project_input =
        super::saved_diagnostics::is_saved_project_input(&source, saved.is_some());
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
    let defer_bed = saved_project_input && saved_diagnostic.is_some();
    if !defer_bed
        && let Some(report) = bed_reduction
        && let Some((old, new)) = project.pending_bed_reduction.take()
    {
        report(old, new);
    }
    if let Some(custom_gcodes) = source.custom_gcodes {
        project.replace_plate_custom_gcodes(custom_gcodes)?;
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
        let removed = project.remove_custom_plate_gcodes();
        super::saved_diagnostics::record_removed_custom_gcodes(
            &mut project,
            removed,
            saved_project_input,
        );
    }
    // CLI::run translates once before transforms and any forced arrangement.
    let bed_changed = old_bed.is_some_and(|bed| bed.changed(&project));
    let old_clearance = old_clearance.filter(|_| !bed_changed);
    if let ProjectInput::SavedCliBytes { placement, .. } = source.input {
        let reduce = placement.and_then(|options| options.bed_reduction);
        let enable_timelapse = placement.is_some_and(|options| options.enable_timelapse);
        project = project.recenter_cli_once(source.plate, enable_timelapse)?;
        if let Some(report) = reduce
            && !defer_bed
            && let Some((old, new)) = project.pending_bed_reduction.take()
        {
            report(old, new);
        }
    }
    crate::downward::check_project(&project, source.plate, source.downward.take());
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
    if saved_project_input {
        super::saved_diagnostics::push_load_events(&mut project, &preparation, source.overrides);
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
    super::saved_diagnostics::flush(&mut project, saved_diagnostic);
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

pub(super) struct AppliedPlate {
    pub(super) project: Project,
    resolved: BoundedResolvedProjectConfig,
    validation_warnings: Vec<crate::ValidationWarning>,
    report_config: ReportConfig,
}

pub(super) fn apply_plate(
    mut project: Project,
    (selected_printer, slicedata_load): (Option<&str>, super::slicedata::load::SliceDataAccess<'_>),
    validation: PlateValidation,
    preparation: Option<(&Preparation, &crate::ConfigOverrides)>,
    after_volume_checks: impl FnOnce(&Project),
) -> Result<AppliedPlate, SliceError> {
    let plate_id = project.first_plate_id();
    // `OrcaSlicer.cpp:6562-6573`: unconditional — if no model-part instance
    // is fully inside the plate's print volume, reject with the upstream
    // -50 family (`Model.cpp:839–852`). Only this pre-apply check uses arrange provenance.
    print_volume::check_volume_gate(&mut project, &validation)?;
    let triangle_count = print_volume::check_instances(
        &mut project,
        validation.max_triangle_count,
        &validation.skip_objects,
    )?;
    let sliced_count = if project.cli_repetitions_arranged {
        project.cli_sliced_count
    } else {
        validation.sliced_count
    };
    after_volume_checks(&project);
    if validation.fresh_plate_map_mode {
        project.apply_fresh_plate_map_mode();
    }
    let base_report_config =
        ReportConfig::from_settings(project.settings(), triangle_count, sliced_count);
    let assembly_settings_applied =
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
    }
    if validation.cli_mixed_filament_checks {
        mixed_filament::check_plate(&project, plate_id)?;
    }
    if validation.cli_manual_filament_check {
        manual_filament::check(&project, new_extruder_count)?;
    }
    let resolved = match preparation {
        Some((context, overrides)) => crate::project::effective_config::phases::resolve_bounded_project_config_with_preparation(&project, context, overrides)?,
        None => resolve_bounded_project_config(&project)?,
    };
    for event in &resolved.saved_diagnostics {
        project.push_saved_project_diagnostic(event.clone());
    }
    super::belt::admit(&project, &resolved)?;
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
    let validation_warnings = if validation.print {
        crate::print::validate::validate_applied_project(
            &project,
            &resolved,
            plate_id,
            selected_printer,
            validation.allow_mix_temp,
        )?
    } else {
        Vec::new()
    };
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
    let report_config = if assembly_settings_applied {
        base_report_config
    } else {
        ReportConfig::from_views(&resolved.views, triangle_count, sliced_count)
    };
    Ok(AppliedPlate {
        project,
        resolved,
        validation_warnings,
        report_config,
    })
}

impl AppliedPlate {
    pub(super) fn admit_slicedata(
        &self,
        access: super::slicedata::load::SliceDataAccess<'_>,
    ) -> Result<(), SliceError> {
        super::slicedata::load::admit_plate(&self.project, &self.resolved, access)
    }

    pub(super) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }

    pub(super) fn prepare(
        self,
        cancel: &crate::CancelToken,
        reuse_shared: bool,
    ) -> Result<ProjectSliceState, SliceError> {
        cancel.check()?;
        let Self {
            project,
            resolved,
            validation_warnings,
            report_config,
        } = self;
        // OrcaSlicer writes the config block into every sliced G-code and uses it
        // as the machine/layer template placeholder source (`GCode.cpp` config
        // export), not only for Bambu Lab printers.
        let mut config_block = Vec::new();
        // `wipe_tower_x`/`_y` echo the sliced plate's entry: `get_at(print.get_plate_index())`
        // (`GCode.cpp:8342-8346` at v2.5.0-beta `345efec64`).
        write_config_block(
            &resolved.views,
            (
                &project.documents().project_settings_raw,
                project.documents().config_composer,
            ),
            project.current_plate_index(),
            (None, resolved.is_bbl),
            &mut config_block,
        )?;
        let config_block = (!config_block.is_empty()).then_some(config_block);
        let scale = CoordinateScale::Normal;
        let planned_objects = plan_project(&project, &resolved, scale, |_, _, _, _| {})?;
        let layout = super::shared::SharedLayout::new(&resolved.objects, reuse_shared);
        let planned_objects = planned_objects
            .into_iter()
            .enumerate()
            .filter_map(|(index, plan)| layout.keeps_full(index).then_some(plan))
            .collect();
        let projected_objects =
            prepare_projected_objects(project.objects(), &resolved.objects, planned_objects)?;
        let mut looped_objects = slice_projected_objects(
            (project.objects(), &resolved.objects),
            projected_objects,
            scale,
            (
                &resolved.views.full.filament.region,
                resolved.logical_filament_count,
                resolved.process_variant_indices.as_slice(),
            ),
            cancel,
        )?;
        super::belt::align_active_purge_plans(&mut looped_objects, &resolved);
        Ok(ProjectSliceState {
            project,
            resolved,
            config_block,
            scale,
            looped_objects,
            validation_warnings,
            loaded: None,
            report_config,
        })
    }
}

impl ProjectSliceState {
    pub(super) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }
}
