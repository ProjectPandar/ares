use crate::{
    ProcessPrintSequence, SliceError,
    arrangement::imex_zones::{
        IMEX_PRIMARY_MODE, parse_imex_active_tools, parse_imex_head_filament_map,
    },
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
    initial: usize,
) -> Result<Value, SliceError> {
    let settings = &traversal.resolved.views.full;
    let prescan;
    // GCode.cpp:3614-3645,3833-3835,3881: by-object always leaves the last
    // object instance's prescan ordering in scope; by-layer uses the export
    // ordering. Both are logical-filament indexed.
    let tools = match settings.process.print.print_sequence {
        ProcessPrintSequence::ByLayer => schedule.tool_ordering.all_extruders(),
        ProcessPrintSequence::ByObject => {
            prescan = last_prescan_ordering(traversal, prepared, schedule)?;
            prescan.all_extruders()
        }
    };
    let mut used =
        vec![Value::option_bool(false); settings.filament.gcode.filament_diameter.0.len().max(64)];
    for &id in tools {
        used[id] = Value::option_bool(true);
    }
    add_imex_secondary_slots(traversal, initial, &mut used);
    Ok(Value::List(used))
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
