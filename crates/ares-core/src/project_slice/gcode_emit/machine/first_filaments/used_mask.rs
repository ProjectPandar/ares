use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, SliceError, decode_config_value_by_key,
    project_slice::{
        island_print_order::PreparedPostIslandPrintOrder,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use std::collections::BTreeSet;

use crate::arrangement::imex_zones::{
    IMEX_PRIMARY_MODE, parse_imex_active_tools, parse_imex_head_filament_map,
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
    initial: usize,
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
    if settings.printer.gcode.is_imex.0 && !traversal.objects.is_empty() {
        mark_imex_secondary_slots(settings, traversal, initial, &mut used);
    }
    Ok(Some(Value::List(used)))
}

fn mark_imex_secondary_slots(
    settings: &crate::ProjectSettings,
    traversal: &PreparedPostClassicTraversal,
    initial: usize,
    used: &mut [Value],
) {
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
    let printer = &settings.printer.gcode;
    let roster = printer
        .imex_mode_names
        .0
        .iter()
        .position(|name| name == active_mode)
        .and_then(|index| printer.imex_mode_active_tools.0.get(index))
        .map(String::as_str)
        .unwrap_or("");
    let active_physicals: Vec<i32> = parse_imex_active_tools(roster)
        .into_iter()
        .map(|(physical, _)| physical)
        .collect();
    let pem = &printer.physical_extruder_map.0;
    let primary_physical = pem.get(initial).map_or(-1, |value| value.0);
    let plate_map = parse_imex_head_filament_map(&first.object.imex_head_filament_map.0);
    let mut seen = BTreeSet::new();
    for physical in active_physicals {
        let Some(logical) = imex_secondary_logical(physical, primary_physical, pem, &plate_map)
        else {
            continue;
        };
        if !seen.insert(logical) {
            continue;
        }
        let Some(slot) = used.get_mut(logical) else {
            continue;
        };
        *slot = Value::option_bool(true);
    }
}

fn imex_secondary_logical(
    physical: i32,
    primary_physical: i32,
    pem: &[crate::OrcaInt],
    plate_map: &std::collections::BTreeMap<i32, usize>,
) -> Option<usize> {
    if physical == primary_physical {
        return None;
    }
    let mapped = plate_map
        .get(&physical)
        .copied()
        .filter(|&slot| slot < pem.len());
    if mapped.is_some() {
        return mapped;
    }
    if pem.is_empty() {
        return (physical == 0).then_some(0);
    }
    pem.iter().position(|value| value.0 == physical)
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
