//! `OozePrevention` (`GCode.cpp:267–309,2280–2283`).

use super::{super::temperature::physical_heater_for, change::Context, motion::EmitState};

pub(super) fn pre(output: &mut Vec<u8>, state: &EmitState, context: Context<'_>) {
    let full = &context.traversal.resolved.views.full;
    if !full.process.print.ooze_prevention.0 || state.options.single_extruder_multi_material {
        return;
    }
    let id = state.extruders.active_id();
    // Print.cpp:3612-3627: by-object without a wipe tower leaves
    // m_tool_ordering empty, so OozePrevention::pre_toolchange never sees
    // a last use (GCode.cpp:481-514).
    let by_object_without_tower = full.process.print.print_sequence
        == crate::ProcessPrintSequence::ByObject
        && !crate::project::effective_config::usage::has_wipe_tower(
            full,
            full.filament.gcode.filament_diameter.0.len(),
        );
    // GCode.cpp:481–495: another filament can still need the outgoing heater.
    let mut is_last_use = false;
    if let Some(ordering) = context.tool_ordering.filter(|_| !by_object_without_tower)
        && !ordering.layers.is_empty()
    {
        let printer = &full.printer.gcode;
        let heater = physical_heater_for(printer, id);
        is_last_use = ordering.is_last_extrusion_layer(context.print_z, id);
        for &filament in ordering.all_extruders() {
            if is_last_use && physical_heater_for(printer, filament) == heater {
                is_last_use = ordering.is_last_extrusion_layer(context.print_z, filament);
            }
        }
    }
    if is_last_use {
        super::super::temperature::append_logical(output, &full.printer.gcode, 0, false, Some(id));
        output.pop();
        output.extend_from_slice(b" ;cooldown\n");
        return;
    }
    let idle = at(&full.filament.print.idle_temperature, id);
    let delta = full.process.print.standby_temperature_delta.0;
    let temperature = if idle != 0 {
        idle
    } else if delta != 0 {
        operating(state, context).wrapping_add(delta)
    } else {
        return;
    };
    super::super::temperature::append_logical(
        output,
        &full.printer.gcode,
        temperature as u32,
        false,
        Some(id),
    );
    output.pop();
    output.extend_from_slice(b" ;cooldown\n");
}

pub(super) fn preheat_for_tower(
    output: &mut Vec<u8>,
    state: &EmitState,
    incoming: usize,
    context: Context<'_>,
) {
    if !context.defer_temp_wait {
        return;
    }
    let full = &context.traversal.resolved.views.full;
    let filament = &full.filament.print;
    let ordinary = at(&filament.nozzle_temperature, incoming);
    let target = context.temperature_override.unwrap_or_else(|| {
        if context.layer_num < 0
            || state.on_first_layer
            || context.print_z.abs() < 1e-4
            || ordinary <= 0
        {
            at(&filament.nozzle_temperature_initial_layer, incoming)
        } else {
            ordinary
        }
    });
    if target > 0 {
        // GCodeWriter.cpp:359–372 maps the incoming logical filament to its heater.
        super::super::temperature::append_logical(
            output,
            &full.printer.gcode,
            target as u32,
            false,
            Some(incoming),
        );
    }
}

pub(super) fn post(output: &mut Vec<u8>, state: &EmitState, context: Context<'_>) {
    let full = &context.traversal.resolved.views.full;
    let print = &full.process.print;
    if !context.defer_temp_wait
        && print.ooze_prevention.0
        && !state.options.single_extruder_multi_material
        && print.standby_temperature_delta.0 != 0
    {
        super::super::temperature::append_logical(
            output,
            &full.printer.gcode,
            operating(state, context) as u32,
            true,
            Some(state.extruders.active_id()),
        );
    }
}

fn operating(state: &EmitState, context: Context<'_>) -> i32 {
    let filament = &context.traversal.resolved.views.full.filament.print;
    let id = state.extruders.active_id();
    let ordinary = at(&filament.nozzle_temperature, id);
    if context.layer_num < 0 || state.layer_index == 0 || ordinary == 0 {
        at(&filament.nozzle_temperature_initial_layer, id)
    } else {
        ordinary
    }
}

fn at(values: &crate::OrcaInts, id: usize) -> i32 {
    values
        .0
        .get(id)
        .or_else(|| values.0.first())
        .map_or(200, |value| value.0)
}
