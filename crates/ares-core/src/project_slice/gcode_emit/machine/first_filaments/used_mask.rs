use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, SliceError, decode_config_value_by_key,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::super::{layers::Schedule, value::Value};

pub(super) fn resolve(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
) -> Result<Option<Value>, SliceError> {
    let settings = &traversal.resolved.views.full;
    // GCode.cpp:3833–3835,3881 takes logical tools from the export ordering.
    let tools = match settings.process.print.print_sequence {
        ProcessPrintSequence::ByLayer => schedule.export_ordering().all_extruders(),
        ProcessPrintSequence::ByObject
            if !settings.printer.gcode.is_imex.0
                && !settings.printer.remaining.belt_printer.0
                && !requests_dynamic_ordering(traversal) =>
        {
            schedule.export_ordering().all_extruders()
        }
        ProcessPrintSequence::ByObject => return Ok(None),
    };
    let mut used =
        vec![Value::option_bool(false); settings.filament.gcode.filament_diameter.0.len().max(64)];
    for &id in tools {
        used[id] = Value::option_bool(true);
    }
    Ok(Some(Value::List(used)))
}

fn requests_dynamic_ordering(traversal: &PreparedPostClassicTraversal) -> bool {
    // Print.cpp:5057–5064: Auto For Flush alone may still use a static map.
    let project = &traversal.resolved.views.full.project;
    let key = "enable_filament_dynamic_map";
    project.print.nozzle_diameter.0.len() > 1
        && project.gcode.filament_map_mode == ProjectFilamentMapMode::AutoForFlush
        && traversal
            .project
            .documents()
            .project_settings_raw
            .get(key)
            .and_then(|value| value.token())
            .and_then(|wire| decode_config_value_by_key(key, &wire).ok())
            .is_some_and(|value| value == "true")
}
