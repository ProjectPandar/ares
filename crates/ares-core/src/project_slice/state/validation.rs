use crate::{Project, SliceError};

use super::{Preparation, ProjectSliceState, apply_plate};

pub(in crate::project_slice) fn prepare_loaded_project_slice_with_validation(
    (project, fit_tower): (Project, bool),
    (plate, selected_printer): (Option<u32>, Option<&str>),
    validation: PlateValidation,
    (preparation, report): (
        Option<(&Preparation, &crate::ConfigOverrides)>,
        Option<&mut crate::SlicedPlate>,
    ),
    (cancel, reuse_shared, slicedata_load): (
        &crate::CancelToken,
        bool,
        super::super::slicedata::load::SliceDataAccess<'_>,
    ),
) -> Result<ProjectSliceState, SliceError> {
    cancel.check()?;
    let mut project = crate::plater::initialize_slice_plates(project);
    if !project
        .documents()
        .project_settings_raw
        .contains_key("flush_volumes_matrix")
        && project
            .documents()
            .project_settings_raw
            .contains_key("filament_colour")
        && let Some((context, overrides)) = preparation
    {
        project.prepare_cli_flush_matrix(context, overrides)?;
    }
    let project = if fit_tower {
        crate::plater::fit_slice_wipe_tower(project, plate, preparation)?
    } else {
        project
    };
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
    apply_plate(
        selected,
        (selected_printer, slicedata_load),
        validation,
        preparation,
        |project| {
            if let Some(report) = report {
                super::report::fill_report_config(project, report);
            }
        },
    )?
    .prepare(cancel, reuse_shared)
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
}
