use crate::{
    Project, SliceError,
    geometry::CoordinateScale,
    options::write_config_block,
    project::effective_config::{
        resolve_bounded_project_config, types::BoundedResolvedProjectConfig,
    },
};

mod manual_filament;
mod placement;
mod print_volume;
mod report;
pub(crate) use print_volume::{
    BedShape, Circle, PrintVolume, global_bed_points, instance_partly_outside,
};
use report::ReportConfig;

use super::{
    looped_intersections::LoopedPrintObject,
    planning::plan_project,
    raw_intersections::{prepare_projected_objects, slice_projected_objects},
};

pub(super) struct ProjectSliceState {
    pub(super) project: Project,
    pub(super) resolved: BoundedResolvedProjectConfig,
    pub(super) config_block: Option<Vec<u8>>,
    pub(super) scale: CoordinateScale,
    pub(super) looped_objects: Vec<LoopedPrintObject>,
    pub(super) validation_warnings: Vec<&'static str>,
    report_config: ReportConfig,
}

pub(super) fn prepare_project_source(
    source: super::ProjectSource<'_>,
    cli_manual_filament_check: bool,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<ProjectSliceState, SliceError> {
    cancel.check()?;
    let mut validation = PlateValidation {
        print: source.validate_print,
        max_triangle_count: source.max_triangle_count,
        allow_mix_temp: source.allow_mix_temp,
        cli: source.cli,
        cli_manual_filament_check,
        fresh_plate_map_mode: source.uses_fresh_plate_map_mode(),
        skip_fresh_stl: source.input.skip_fresh_stl(),
        ..Default::default()
    };
    let overrides = source.overrides;
    let loaded = load_project_source(source)?;
    cancel.check()?;
    validation.arranged_without_rotations = loaded.arranged_without_rotations;
    prepare_loaded_project_slice_with_validation(
        loaded.project,
        (loaded.plate, None),
        validation,
        Some((&loaded.preparation, overrides)),
        (cancel, reuse_shared),
    )
}

type Preparation = crate::options::flush_matrix::PreparationContext;

pub(super) struct LoadedSlice {
    pub(super) project: Project,
    pub(super) plate: Option<u32>,
    pub(super) preparation: Preparation,
    pub(super) arranged_without_rotations: bool,
}

pub(super) fn load_project_source(
    mut source: super::ProjectSource<'_>,
) -> Result<LoadedSlice, SliceError> {
    let saved = placement::saved_project(&source);
    let old_bed = saved.map(crate::project::LoadedProfileProject::capture_cli_bed);
    let old_clearance = saved
        .filter(|_| source.plate.is_some_and(|id| id > 0))
        .map(|loaded| placement::saved_clearance(loaded.project()));
    let (mut project, mut preparation) = source.input.load(
        source.overrides,
        source.refresh,
        source.system_catalog,
        (
            source.validate_post_process,
            source.skip_modified_gcodes,
            source.loaded,
        ),
    )?;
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
    if let Some(sync) = source.hub_ams {
        sync.apply(&mut project, &mut preparation)?;
    }
    if source.validate_config {
        project.settings().validate_loaded_config(
            &project.documents().project_settings_raw,
            source.validate_loaded_config,
        )?;
    }
    use super::ProjectInput;
    if matches!(source.input, ProjectInput::SavedCliBytes { .. })
        && !project.documents().bbl_family_3mf
    {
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
        project.initialize_cli_loaded_project_config(filament_count, true);
    }
    if source.skip_modified_gcodes {
        project.remove_custom_plate_gcodes();
    }
    // CLI::run translates once before transforms and any forced arrangement.
    let change = old_bed.and_then(|bed| bed.change(&project));
    let old_clearance = old_clearance.filter(|_| change.is_none());
    if let Some(change) = change
        && !project.plates().is_empty()
        && ["printable_area", "printable_height", "bed_exclude_area"]
            .iter()
            .any(|key| source.overrides.contains_key(key))
        && let ProjectInput::SavedCliBytes {
            placement: Some(options),
            ..
        } = source.input
    {
        project = change.apply(project, source.plate, options)?;
    }
    crate::downward::check_project(&project, source.plate, source.downward.take());
    if let ProjectInput::SavedCliBytes { transforms, .. } = source.input
        && !transforms.is_empty()
    {
        project.apply_cli_saved_transforms(source.plate, transforms)?;
    }
    if source.orient {
        crate::plater::apply_cli_orientation(&mut project, source.plate)?;
    }
    let (mut project, arranged_without_rotations) = placement::arrange(
        project,
        source.input,
        source.plate,
        source.refresh.is_some(),
        old_clearance,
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
    })
}

#[derive(Default)]
pub(super) struct PlateValidation {
    pub(super) print: bool,
    pub(super) cli: bool,
    pub(super) max_triangle_count: i32,
    pub(super) allow_mix_temp: bool,
    pub(super) cli_manual_filament_check: bool,
    pub(super) arranged_without_rotations: bool,
    pub(super) fresh_plate_map_mode: bool,
    pub(super) skip_fresh_stl: bool,
}

pub(super) fn prepare_loaded_project_slice_with_validation(
    project: Project,
    (plate, selected_printer): (Option<u32>, Option<&str>),
    validation: PlateValidation,
    preparation: Option<(&Preparation, &crate::ConfigOverrides)>,
    (cancel, reuse_shared): (&crate::CancelToken, bool),
) -> Result<ProjectSliceState, SliceError> {
    cancel.check()?;
    let project = crate::plater::initialize_slice_plates(project);
    let project = crate::plater::fit_slice_wipe_tower(project, plate)?;
    apply_plate(
        project.select_plate(plate)?,
        selected_printer,
        validation,
        preparation,
        |_| {},
    )?
    .prepare(cancel, reuse_shared)
}

pub(super) struct AppliedPlate {
    project: Project,
    resolved: BoundedResolvedProjectConfig,
    validation_warnings: Vec<&'static str>,
    report_config: ReportConfig,
}

pub(super) fn apply_plate(
    mut project: Project,
    selected_printer: Option<&str>,
    validation: PlateValidation,
    preparation: Option<(&Preparation, &crate::ConfigOverrides)>,
    after_volume_checks: impl FnOnce(&Project),
) -> Result<AppliedPlate, SliceError> {
    let plate_id = project.first_plate_id();
    // `OrcaSlicer.cpp:6562-6573`: unconditional — if no model-part instance
    // is fully inside the plate's print volume, reject with the upstream
    // -50 family (`Model.cpp:839–852`). Only this pre-apply check uses arrange provenance.
    if print_volume::update_print_volume_state(&mut project)? == 0 {
        return Err(if validation.arranged_without_rotations {
            SliceError::EmptyVolumeAfterUnrotatedArrange {
                plate_index: plate_id,
            }
        } else {
            SliceError::EmptyVolumeBeforeApply
        });
    }
    // OrcaSlicer.cpp:6580–6589,6670–6673: fresh IDs match together after the volume gate.
    if validation.skip_fresh_stl {
        return Err(SliceError::NoPrintableObjectsAfterSkip);
    }
    let triangle_count = print_volume::check_instances(&project, validation.max_triangle_count)?;
    after_volume_checks(&project);
    if validation.fresh_plate_map_mode {
        project.apply_fresh_plate_map_mode();
    }
    let base_report_config = ReportConfig::from_settings(project.settings(), triangle_count);
    let assembly_settings_applied =
        project.apply_assembly_plate_settings(preparation.map(|(_, overrides)| overrides))?;
    if let Some((_, overrides)) = preparation {
        if validation.cli {
            project.reapply_plate_cli_overrides(overrides);
        }
        project.apply_cli_filament_maps(overrides)?;
    }
    if validation.cli_manual_filament_check {
        manual_filament::check(&project)?;
    }
    let resolved = match preparation {
        Some((context, overrides)) => crate::project::effective_config::phases::resolve_bounded_project_config_with_preparation(&project, context, overrides)?,
        None => resolve_bounded_project_config(&project)?,
    };
    super::belt::admit(&project, &resolved)?;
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
    let report_config = if assembly_settings_applied {
        base_report_config
    } else {
        ReportConfig::from_settings(&resolved.views.full, triangle_count)
    };
    Ok(AppliedPlate {
        project,
        resolved,
        validation_warnings,
        report_config,
    })
}

impl AppliedPlate {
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
            None,
            &mut config_block,
        )?;
        let config_block = (!config_block.is_empty()).then_some(config_block);
        let scale = CoordinateScale::from_printable_area(
            &resolved.views.full.printer.remaining.printable_area,
        );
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
            report_config,
        })
    }
}

impl ProjectSliceState {
    pub(super) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }
}
