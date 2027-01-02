use super::{AppliedPlate, PlateValidation, Preparation, ReportConfig, print_volume};
use crate::project::effective_config::{
    phases, resolve_bounded_project_config, resolve_session_bounded_project_config,
};
use crate::{Project, SliceError};

pub(in crate::project_slice) struct PlatePreparation<'a> {
    pub(in crate::project_slice) preparation: Option<(&'a Preparation, &'a crate::ConfigOverrides)>,
    pub(in crate::project_slice) saved_diagnostic:
        Option<&'a dyn Fn(crate::SavedProjectDiagnostic)>,
}

pub(in crate::project_slice) fn apply_plate(
    mut project: Project,
    (selected_printer, slicedata_load, scene): (
        Option<&str>,
        super::super::slicedata::load::SliceDataAccess<'_>,
        Option<&Project>,
    ),
    validation: PlateValidation,
    PlatePreparation {
        preparation,
        saved_diagnostic,
    }: PlatePreparation<'_>,
    after_volume_checks: impl FnOnce(&Project),
) -> Result<AppliedPlate, SliceError> {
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
    if validation.cli_mixed_filament_checks {
        super::mixed_filament::check_plate(&project, plate_id)?;
    }
    if let Some((_, overrides)) = preparation {
        if validation.cli {
            project.reapply_plate_cli_overrides(overrides)?;
        }
        project.normalize_cli_nozzle_volume_types(
            overrides,
            new_extruder_count,
            &loaded_default_volume_types,
        )?;
        project.apply_cli_filament_maps(overrides, new_extruder_count)?;
    }
    if validation.cli {
        project.prepare_cli_extruder_ams_counts(new_extruder_count);
    } else {
        project.prepare_window_ams_counts();
    }
    if validation.cli_manual_filament_check {
        super::manual_filament::check(&project, new_extruder_count)?;
    }
    after_volume_checks(&project);
    if !validation.cli {
        project.clamp_filament_selectors();
    }
    let checked = if placement_checks {
        let prepared = if validation.cli {
            match preparation {
                Some((context, overrides)) => {
                    phases::prepared_source(&project, context, overrides)?
                }
                None => project.settings().clone(),
            }
        } else {
            crate::project::effective_config::session_source(&project)?
        };
        Some(
            print_volume::check_volume_gate_with_settings(&mut project, &validation, &prepared)
                .and_then(|()| {
                    print_volume::check_instances(
                        &mut project,
                        validation.max_triangle_count,
                        &validation.skip_objects,
                    )
                }),
        )
    } else {
        None
    };
    let resolved = match (validation.cli, preparation) {
        (true, Some((context, overrides))) => {
            phases::resolve_bounded_project_config_with_preparation(&project, context, overrides)?
        }
        (true, None) => resolve_bounded_project_config(&project)?,
        (false, _) => resolve_session_bounded_project_config(&project)?,
    };
    for event in &resolved.saved_diagnostics {
        project.push_saved_project_diagnostic(event.clone());
    }
    super::super::saved_diagnostics::flush_pending(&mut project, saved_diagnostic);
    let placement = if placement_checks {
        crate::plater::validate_placement(scene.unwrap_or(&project), &project, &resolved)?
    } else {
        crate::plater::PlacementNotices::default()
    };
    let report_config = match checked {
        Some(Ok(triangle_count)) => {
            ReportConfig::from_project(&project, triangle_count, sliced_count)
        }
        Some(Err(error))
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
        Some(Err(error)) => return Err(error),
        None => base_report_config.expect("non-placement volume checks ran"),
    };
    let blocking_message = placement.plate.filament_printable.clone().or_else(|| {
        placement.plate.mixed_filament_broken_used.then(|| {
            placement
                .plate
                .mixed_filament_broken
                .clone()
                .unwrap_or_else(|| crate::plater::MIXED_FILAMENT_BROKEN_TEXT.to_owned())
        })
    });
    if let Some(message) = blocking_message {
        let error = crate::print::validate::placement_validation_error(
            &resolved.views.full,
            plate_id,
            message,
        )
        .with_validation_placement(placement.clone());
        return Ok(AppliedPlate {
            report_config: ReportConfig::from_project(&project, 0, sliced_count),
            project,
            resolved,
            validation_warnings: Vec::new(),
            placement,
            blocking_error: Some(error),
        });
    }
    super::super::belt::admit(&project, &resolved).map_err(|error| {
        if placement_checks {
            error.with_validation_placement(placement.clone())
        } else {
            error
        }
    })?;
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
    super::super::slicedata::load::admit_plate(&project, &resolved, slicedata_load)?;
    Ok(AppliedPlate {
        project,
        resolved,
        validation_warnings,
        placement,
        report_config,
        blocking_error: None,
    })
}
