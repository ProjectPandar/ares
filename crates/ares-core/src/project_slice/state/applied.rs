use super::super::{
    planning::plan_project,
    raw_intersections::{prepare_projected_objects, slice_projected_objects},
    slicedata,
};
use super::{
    Preparation, ProjectSliceState, ReportConfig, manual_filament, mixed_filament, print_volume,
    validation::PlateValidation,
};
use crate::{
    Project, SliceError,
    geometry::CoordinateScale,
    options::write_config_block,
    project::effective_config::{
        resolve_bounded_project_config, types::BoundedResolvedProjectConfig,
    },
};

pub(in crate::project_slice) struct AppliedPlate {
    project: Project,
    resolved: BoundedResolvedProjectConfig,
    validation_warnings: Vec<crate::ValidationWarning>,
    report_config: ReportConfig,
}

pub(in crate::project_slice) fn apply_plate(
    mut project: Project,
    (selected_printer, slicedata_load): (Option<&str>, slicedata::load::SliceDataAccess<'_>),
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
    super::super::belt::admit(&project, &resolved)?;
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
    super::super::slicedata::load::admit_plate(&project, &resolved, slicedata_load)?;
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
    pub(in crate::project_slice) fn admit_slicedata(
        &self,
        access: slicedata::load::SliceDataAccess<'_>,
    ) -> Result<(), SliceError> {
        super::super::slicedata::load::admit_plate(&self.project, &self.resolved, access)
    }

    pub(in crate::project_slice) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }

    pub(in crate::project_slice) fn prepare(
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
        let layout = super::super::shared::SharedLayout::new(&resolved.objects, reuse_shared);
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
        super::super::belt::align_active_purge_plans(&mut looped_objects, &resolved);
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
    pub(in crate::project_slice) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }
}
