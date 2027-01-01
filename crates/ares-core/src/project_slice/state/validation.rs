use crate::{Project, SavedProjectDiagnostic, SliceError};

type ValidationLoad<'a> = (
    &'a crate::CancelToken,
    super::super::slicedata::load::SliceDataAccess<'a>,
    Option<&'a dyn Fn(SavedProjectDiagnostic)>,
);

use super::{AppliedPlate, Preparation, apply_plate};

pub(in crate::project_slice) fn prepare_loaded_project_plate_with_validation(
    (mut project, fit_tower): (Project, bool),
    (plate, selected_printer): (Option<u32>, Option<&str>),
    validation: PlateValidation,
    (preparation, report): (
        Option<(&Preparation, &crate::ConfigOverrides)>,
        Option<&mut crate::SlicedPlate>,
    ),
    (cancel, slicedata_load, saved_diagnostic): ValidationLoad<'_>,
) -> Result<AppliedPlate, SliceError> {
    cancel.check()?;
    if validation.cli_selected_import
        && let Some(plate) = plate.filter(|&plate| plate > 0)
    {
        project.prepare_import_scope(Some(plate));
    }
    let project = crate::plater::initialize_slice_plates(project);
    let fit_preparation = validation.cli.then_some(preparation).flatten();
    let mut project = if fit_tower {
        crate::plater::fit_slice_wipe_tower(project, plate, fit_preparation)?
    } else {
        project
    };
    super::super::saved_diagnostics::flush(&mut project, saved_diagnostic);
    if validation.cli_precheck {
        let _ = project.select_plate(plate)?;
        return Err(SliceError::CliPrecheckComplete);
    }
    // Assembled export re-selects its sole plate without repeating the importer's
    // selected-plate scope (`bbs_3mf.cpp:2337-2358`); mirror the direct STL slice path.
    let selected = match plate {
        Some(id) if project.is_cli_assembled() => project.plate_view(id, false)?,
        _ => project.select_plate(plate)?,
    };
    let mut applied = apply_plate(
        selected,
        (
            selected_printer,
            slicedata_load,
            validation.placement_checks.then_some(&project),
        ),
        validation,
        super::PlatePreparation {
            preparation,
            saved_diagnostic,
        },
        |project| {
            if let Some(report) = report {
                super::report::fill_report_config(project, report);
            }
        },
    )?;
    super::super::saved_diagnostics::flush_pending(&mut applied.project, saved_diagnostic);
    Ok(applied)
}

#[derive(Default)]
pub(in crate::project_slice) struct PlateValidation {
    pub(in crate::project_slice) print: bool,
    pub(in crate::project_slice) cli: bool,
    pub(in crate::project_slice) cli_mixed_filament_checks: bool,
    pub(in crate::project_slice) max_triangle_count: i32,
    pub(in crate::project_slice) allow_mix_temp: bool,
    pub(in crate::project_slice) cli_manual_filament_check: bool,
    pub(in crate::project_slice) arranged_without_rotations: bool,
    pub(in crate::project_slice) fresh_plate_map_mode: bool,
    pub(in crate::project_slice) skip_fresh_stl: bool,
    pub(in crate::project_slice) skip_objects: Vec<i32>,
    pub(in crate::project_slice) sliced_count: Option<u32>,
    pub(in crate::project_slice) cli_precheck: bool,
    pub(in crate::project_slice) cli_selected_import: bool,
    pub(in crate::project_slice) placement_checks: bool,
}
