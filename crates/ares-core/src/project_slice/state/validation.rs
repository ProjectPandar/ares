use crate::{Project, SliceError};

use super::{Preparation, ProjectSliceState, apply_plate};

pub(in crate::project_slice) fn prepare_loaded_project_slice_with_validation(
    (project, fit_tower): (Project, bool),
    (plate, selected_printer): (Option<u32>, Option<&str>),
    validation: PlateValidation,
    preparation: Option<(&Preparation, &crate::ConfigOverrides)>,
    (cancel, reuse_shared, slicedata_load, report): (
        &crate::CancelToken,
        bool,
        super::super::slicedata::load::SliceDataAccess<'_>,
        Option<&mut crate::SlicedPlate>,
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
    apply_plate(
        project.select_plate(plate)?,
        (selected_printer, slicedata_load),
        validation,
        preparation,
        |plate_project| {
            // `OrcaSlicer.cpp:6925-6932`: populate `sliced_info` print summary fields
            // from `m_print_config` after volume/triangle checks, before `Print::apply`
            // and `Print::empty()` (`:7047-7055`).
            if let Some(report) = report {
                let process = &plate_project.settings().process;
                report.layer_height = f64::from(process.object.layer_height.0 as f32);
                report.wall_loops = process.region.wall_loops.0;
                report.sparse_infill_density =
                    f64::from(process.region.sparse_infill_density.0 as f32);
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
}
