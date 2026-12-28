use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, SliceError,
    arrangement::imex_zones::{
        IMEX_PRIMARY_MODE, parse_imex_active_tools, parse_imex_head_filament_map,
    },
    decode_config_value_by_key,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::super::{layers::Schedule, value::Value};

pub(super) fn resolve(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    initial: usize,
) -> Result<Option<Value>, SliceError> {
    let settings = &traversal.resolved.views.full;
    // GCode.cpp:3833-3835,3881 takes logical tools from the export ordering.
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
    add_imex_secondary_slots(traversal, initial, &mut used);
    Ok(Some(Value::List(used)))
}

// GCode.cpp:3386-3410,3856-3878: mark logical slots for active secondary
// IMEX carriages. The primary is skipped because the ordering above already
// lists the slots assigned to the plate's objects.
fn add_imex_secondary_slots(
    traversal: &PreparedPostClassicTraversal,
    initial: usize,
    used: &mut [Value],
) {
    let settings = &traversal.resolved.views.full;
    let gcode = &settings.printer.gcode;
    if !gcode.is_imex.0 || traversal.objects.is_empty() {
        return;
    }
    let (first, _) = traversal.print_object_config(0);
    let raw_mode = first.object.imex_parallel_mode.0.as_str();
    let active_mode = if raw_mode.is_empty() {
        IMEX_PRIMARY_MODE
    } else {
        raw_mode
    };
    if active_mode == IMEX_PRIMARY_MODE {
        return;
    }
    let row = gcode
        .imex_mode_names
        .0
        .iter()
        .position(|name| name == active_mode);
    let Some(roster) = row
        .and_then(|index| gcode.imex_mode_active_tools.0.get(index))
        .filter(|roster| !roster.is_empty())
    else {
        return;
    };
    let plate_map = parse_imex_head_filament_map(&first.object.imex_head_filament_map.0);
    let pem = &gcode.physical_extruder_map.0;
    let primary_physical = pem.get(initial).map_or(-1, |value| value.0);
    let mut seen = std::collections::BTreeSet::new();
    for (physical, _) in parse_imex_active_tools(roster) {
        if physical == primary_physical {
            continue;
        }
        let logical = plate_map
            .get(&physical)
            .copied()
            .filter(|&slot| slot < pem.len())
            .or_else(|| pem.iter().position(|route| route.0 == physical));
        if let Some(logical) = logical
            && seen.insert(logical)
            && logical < used.len()
        {
            used[logical] = Value::option_bool(true);
        }
    }
}

fn requests_dynamic_ordering(traversal: &PreparedPostClassicTraversal) -> bool {
    // Print.cpp:5057-5064: Auto For Flush alone may still use a static map.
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
