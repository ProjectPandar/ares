use super::super::super::export_started;
use super::filament_map_recommend;
use crate::ProjectSettings;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{ProjectFilamentMapMode, SliceError};

pub(super) fn validate_master_head(
    traversal: &PreparedPostClassicTraversal,
    used: &[usize],
    (is_bbl, multiple_nozzles): (bool, bool),
    (is_manual_group, automatic): (bool, bool),
) -> Result<(), SliceError> {
    let current = &traversal.resolved.views.full;
    let master = current.printer.gcode.master_extruder_id.0;
    let head_count = current.project.print.nozzle_diameter.0.len();
    let master_in_range = master >= 1 && usize::try_from(master).is_ok_and(|id| id <= head_count);
    if master_in_range {
        return Ok(());
    }
    let plate_index = traversal.project.first_plate_id();
    // ToolOrdering.cpp:1770-1797: Manual/Nozzle Manual return before the
    // master-seeded map, and the context at :1807 handles several nozzles;
    // only the one-nozzle Auto path passes an unchecked master nozzle id.
    // BBL reaches the printable check at :3094 and returns its clean error.
    let native_auto_single_nozzle = !is_bbl
        && !multiple_nozzles
        && head_count == 1
        && !is_manual_group
        && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual;
    if native_auto_single_nozzle {
        return Err(SliceError::slicing(
            current,
            plate_index,
            "master_extruder_id out of range",
            export_started(current),
        ));
    }
    if is_bbl
        && !is_manual_group
        && !automatic
        && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual
        && let Err((filament_id, filament_type, extruder)) =
            filament_map_recommend::check_filament_printable_with_extruders(
                current,
                used,
                is_bbl,
                |_| -1,
            )
    {
        return Err(grouping_error(
            current,
            plate_index,
            filament_id,
            filament_type.to_owned(),
            extruder,
        ));
    }
    Ok(())
}

pub(super) fn grouping_error(
    settings: &ProjectSettings,
    plate_index: u32,
    filament_id: usize,
    filament_type: String,
    extruder: i32,
) -> SliceError {
    SliceError::FilamentHeadGrouping {
        filament_id,
        filament_type,
        extruder,
        mode: settings.project.gcode.filament_map_mode,
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    }
}
