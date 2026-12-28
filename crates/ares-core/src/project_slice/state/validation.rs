use crate::{Project, SavedProjectDiagnostic, SliceError};

type ValidationLoad<'a> = (
    &'a crate::CancelToken,
    bool,
    super::super::slicedata::load::SliceDataAccess<'a>,
    Option<&'a dyn Fn(SavedProjectDiagnostic)>,
);

use super::{Preparation, ProjectSliceState, apply_plate};

pub(in crate::project_slice) fn prepare_loaded_project_slice_with_validation(
    (project, fit_tower): (Project, bool),
    (plate, selected_printer): (Option<u32>, Option<&str>),
    validation: PlateValidation,
    preparation: Option<(&Preparation, &crate::ConfigOverrides)>,
    (cancel, reuse_shared, slicedata_load, saved_diagnostic): ValidationLoad<'_>,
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
    let mut project = if fit_tower {
        crate::plater::fit_slice_wipe_tower(project, plate, preparation)?
    } else {
        project
    };
    super::super::saved_diagnostics::flush(&mut project, saved_diagnostic);
    if validation.cli_precheck {
        let _ = project.select_plate(plate)?;
        return Err(SliceError::CliPrecheckComplete);
    }
    let mut applied = apply_plate(
        project.select_plate(plate)?,
        (selected_printer, slicedata_load),
        validation,
        preparation,
        |_| {},
    )?;
    super::super::saved_diagnostics::flush_pending(&mut applied.project, saved_diagnostic);
    applied.prepare(cancel, reuse_shared)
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
