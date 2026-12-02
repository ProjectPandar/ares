use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, SliceError, decode_config_value_by_key,
    project_slice::{
        island_print_order::PreparedPostIslandPrintOrder,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use super::super::super::{
    layers::Schedule,
    tool_ordering::{self, OrderingScope, ToolOrdering},
    value::Value,
};

pub(super) fn resolve(
    traversal: &PreparedPostClassicTraversal,
    prepared: &PreparedPostIslandPrintOrder,
    schedule: &Schedule,
) -> Result<Option<Value>, SliceError> {
    let settings = &traversal.resolved.views.full;
    let prescan;
    // GCode.cpp:3833–3835,3881 takes logical tools from the export ordering.
    let tools = match settings.process.print.print_sequence {
        ProcessPrintSequence::ByLayer => schedule.tool_ordering.all_extruders(),
        ProcessPrintSequence::ByObject
            if !settings.printer.gcode.is_imex.0
                && !settings.printer.remaining.belt_printer.0
                && schedule.tower.is_none()
                && !requests_dynamic_ordering(traversal) =>
        {
            prescan = last_prescan_ordering(traversal, prepared, schedule)?;
            prescan.all_extruders()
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

fn last_prescan_ordering(
    traversal: &PreparedPostClassicTraversal,
    prepared: &PreparedPostIslandPrintOrder,
    schedule: &Schedule,
) -> Result<ToolOrdering, SliceError> {
    // GCode.cpp:3313–3344,3614–3642 visits model instances, not transformation groups.
    let mut instances = Vec::new();
    for (object, copies) in schedule.instances.iter().enumerate() {
        if !copies.is_empty() {
            let (source, group) = traversal.print_object_config(object);
            instances.extend(
                group
                    .instance_indices
                    .iter()
                    .map(|&copy| ((source.source_object_index, copy), object)),
            );
        }
    }
    instances.sort_unstable_by_key(|&(model_order, _)| model_order);
    let (_, last) = instances.pop().expect("printable instance");
    let build = |object, seed_extruder| {
        tool_ordering::build(
            traversal,
            &prepared.objects,
            &prepared.support_layers,
            schedule.raft.as_ref(),
            OrderingScope::ObjectPrescan {
                object,
                seed_extruder,
            },
        )
    };
    let mut seed = None;
    for (_, object) in instances {
        seed = build(object, None)?.first_extruder;
        if seed.is_some() {
            break;
        }
    }
    build(last, seed)
}
