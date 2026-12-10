use crate::{
    Project, SliceError,
    geometry::CoordinateScale,
    options::write_config_block,
    project::{
        CliRefreshBedChange,
        effective_config::{resolve_bounded_project_config, types::BoundedResolvedProjectConfig},
    },
};

mod manual_filament;
mod painted_fuzzy;
mod print_volume;
pub(crate) use print_volume::{
    BedShape, Circle, PrintVolume, global_bed_points, inside_triangle_count,
    instance_partly_outside,
};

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
) -> Result<ProjectSliceState, SliceError> {
    cancel.check()?;
    let plate = source.plate;
    let validation = PlateValidation {
        print: source.validate_print,
        max_triangle_count: source.max_triangle_count,
        allow_mix_temp: source.allow_mix_temp,
        cli_manual_filament_check,
        fresh_plate_map_mode: source.uses_fresh_plate_map_mode(),
        skip_fresh_stl: source.input.skip_fresh_stl(),
        ..Default::default()
    };
    let overrides = source.overrides;
    let (project, preparation) = load_project_source(source)?;
    cancel.check()?;
    prepare_loaded_project_slice_with_validation(
        project,
        (plate, None),
        validation,
        Some((&preparation, overrides)),
        cancel,
    )
}

type Preparation = crate::options::flush_matrix::PreparationContext;

pub(super) fn load_project_source(
    mut source: super::ProjectSource<'_>,
) -> Result<(Project, Preparation), SliceError> {
    let (mut project, mut preparation, bed_change) = source.input.load(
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
    if !matches!(source.input, super::ProjectInput::OptionStl { .. })
        && !source.refresh.is_some_and(|refresh| refresh.is_plater())
    {
        super::compatibility::reject_incompatible_process(
            &project.documents().project_settings_raw,
        )?;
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
        project.initialize_non_bbl_saved_cli_project_config();
    } else if matches!(
        source.input,
        ProjectInput::Bytes(_)
            | ProjectInput::ReplacementCliBytes { .. }
            | ProjectInput::SavedCliBytes { .. }
            | ProjectInput::ImportedThreeMf(_, crate::ThreeMfImportDecision::Project)
    ) || matches!(source.input, ProjectInput::Assembly(assembly) if assembly.archive().is_some())
    {
        let filament_count = project.cli_filament_count();
        project.initialize_cli_loaded_project_config(filament_count, true);
    }
    if source.skip_modified_gcodes {
        project.remove_custom_plate_gcodes();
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
    if let ProjectInput::SavedCliBytes {
        force_arrange: true,
        allow_rotations,
        ..
    }
    | ProjectInput::ReplacementCliBytes {
        force_arrange: true,
        allow_rotations,
        ..
    } = source.input
        && project.documents().bbl_family_3mf
    {
        project = match source.plate.filter(|&plate| plate > 0) {
            Some(plate) => {
                crate::plater::arrange_cli_project_plate(project, plate, allow_rotations)?
            }
            // OrcaSlicer.cpp:5688–5727,6011–6013,6089–6093: pack all saved plates
            // on the refreshed grid and rebuild membership before selecting plate views.
            None if matches!(
                bed_change,
                CliRefreshBedChange::Grown | CliRefreshBedChange::Unchanged
            ) =>
            {
                crate::plater::arrange_cli_saved_project(project, allow_rotations)?
            }
            None if source.refresh.is_none()
                && matches!(source.input, ProjectInput::SavedCliBytes { .. }) =>
            {
                crate::plater::arrange_cli_saved_project(project, allow_rotations)?
            }
            None => project,
        };
    }
    Ok((project, preparation))
}

#[derive(Default)]
pub(super) struct PlateValidation {
    pub(super) print: bool,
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
    cancel: &crate::CancelToken,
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
    .prepare(cancel)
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
            no_printable_objects()
        });
    }
    // OrcaSlicer.cpp:6580–6589,6670–6673: fresh IDs match together after the volume gate.
    if validation.skip_fresh_stl {
        return Err(SliceError::NoPrintableObjectsAfterSkip);
    }
    if validation.max_triangle_count != 0 {
        inside_triangle_count(&project, validation.max_triangle_count)?;
    }
    if validation.cli_manual_filament_check {
        manual_filament::check(&project)?;
    }
    after_volume_checks(&project);
    if validation.fresh_plate_map_mode {
        project.apply_fresh_plate_map_mode();
    }
    let base_report_config = ReportConfig::from_settings(project.settings());
    let assembly_settings_applied =
        project.apply_assembly_plate_settings(preparation.map(|(_, overrides)| overrides))?;
    if let Some((_, overrides)) = preparation {
        project.apply_cli_filament_maps(overrides)?;
    }
    let resolved = match preparation {
        Some((context, overrides)) => crate::project::effective_config::phases::resolve_bounded_project_config_with_preparation(&project, context, overrides)?,
        None => resolve_bounded_project_config(&project)?,
    };
    super::belt::admit(&project, &resolved)?;
    painted_fuzzy::validate(&project, &resolved)?;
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
        return Err(no_printable_objects());
    }
    let report_config = if assembly_settings_applied {
        base_report_config
    } else {
        ReportConfig::from_settings(&resolved.views.full)
    };
    Ok(AppliedPlate {
        project,
        resolved,
        validation_warnings,
        report_config,
    })
}

fn no_printable_objects() -> SliceError {
    SliceError::NoSuitableObjects(
        "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume."
            .to_owned(),
    )
}

impl AppliedPlate {
    pub(super) fn report(&self, report: &mut crate::SlicedPlate) -> Result<(), SliceError> {
        self.report_config.write(&self.project, report)
    }

    pub(super) fn prepare(
        self,
        cancel: &crate::CancelToken,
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
        let planned_objects = plan_project(&project, &resolved, scale, |_, _, _| {})?;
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
    pub(super) fn report(&self, report: &mut crate::SlicedPlate) -> Result<(), SliceError> {
        self.report_config.write(&self.project, report)
    }
}

// OrcaSlicer.cpp:6924–6932 reads these fields from the global print config.
struct ReportConfig {
    layer_height: f32,
    wall_loops: i32,
    sparse_infill_density: f32,
}

impl ReportConfig {
    fn from_settings(settings: &crate::ProjectSettings) -> Self {
        Self {
            layer_height: settings.process.object.layer_height.0 as f32,
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: settings.process.region.sparse_infill_density.0 as f32,
        }
    }

    fn write(&self, project: &Project, report: &mut crate::SlicedPlate) -> Result<(), SliceError> {
        report.triangle_count = inside_triangle_count(project, 0)?;
        report.layer_height = f64::from(self.layer_height);
        report.wall_loops = self.wall_loops;
        report.sparse_infill_density = f64::from(self.sparse_infill_density);
        Ok(())
    }
}
