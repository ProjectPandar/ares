//! Writer tool installation and command (`GCodeWriter.cpp:547–585`).

use super::{EmitState, HeadSlots, MotionOptions};
use crate::project_slice::{
    gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
};

pub(in crate::project_slice::gcode_emit) fn select(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
) {
    // `GCodeWriter::toolchange`: the writer activates the first registered
    // Extruder at or above the requested filament id while the requested id
    // still drives the emitted T command and persistent placeholders.
    let registered = state.extruders.registered_for(filament);
    state.extruders.activate(
        registered,
        &mut state.extruder,
        state.options.single_extruder_multi_material,
    );
    state.extruders.set_requested(filament);
    state.travel_head = state.extruders.active_physical();
    apply_options(state, traversal, registered);
    state.refresh_travel_feedrate();
    apply_offset(state, traversal);
    state.extruder_selected = true;
    publish_head(state, traversal, filament);
}

/// `GCode.cpp:6633-6637`: the active filament may move to a head with other
/// process or filament-variant settings without a filament change.
pub(in crate::project_slice::gcode_emit) fn enter_config_layer(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
    layer_id: usize,
) {
    state.config_layer = layer_id;
    let filament = state.extruders.active_id();
    let fi = active_filament_config_index(state, traversal, filament);
    if state.extruder_selected {
        state.extruders.set_active_config_index(fi);
    }
    if active_nozzle_config_index(state, traversal, filament) != state.options.nozzle_config_index
        || fi != state.options.filament_config_index
        || state.extruders.active_config_index() != state.options.extruder_config_index
    {
        apply_options(state, traversal, filament);
    }
}

/// `GCode.cpp:11052,11386`: `set_extruder` updates the active `Extruder`'s
/// `m_config_index` (`append_tcr` calls `GCodeWriter::toolchange` without it).
pub(in crate::project_slice::gcode_emit) fn sync_active_extruder_config(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
) {
    let filament = state.extruders.active_id();
    let fi = active_filament_config_index(state, traversal, filament);
    state.extruders.set_active_config_index(fi);
    if fi != state.options.extruder_config_index {
        apply_options(state, traversal, filament);
    }
}

/// `GCode::update_layer_related_config` + `update_placeholder_parser_with_variant_params`
/// (`GCode.cpp:6733-6734,10900-10988`).
pub(in crate::project_slice::gcode_emit) fn install_layer_heads(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
) {
    let old = state.extruders.active_physical();
    state.install_layer_heads();
    if state.extruders.active_physical() != old {
        apply_options(state, traversal, state.extruders.active_id());
        apply_offset(state, traversal);
    }
    if let (Some(group), Some(variants)) = (&state.layered_group, &state.variant_placeholders) {
        state.variant_placeholders = Some(variants.for_layer(traversal, group, state.config_layer));
    }
}

fn apply_offset(state: &mut EmitState, traversal: &PreparedPostClassicTraversal) {
    state.extruder_offset =
        super::super::offset::of_head(traversal, state.extruders.active_physical());
    state.offset = (
        state.origin.0 - state.extruder_offset.0,
        state.origin.1 - state.extruder_offset.1,
    );
}

/// `GCode::get_filament_config_index` (`GCode.cpp:5067-5081`, `Print.cpp:5074-5145`).
pub(in crate::project_slice::gcode_emit) fn filament_config_index(
    traversal: &PreparedPostClassicTraversal,
    group: Option<&LayeredNozzleGroupResult>,
    filament: usize,
    layer_id: usize,
) -> usize {
    let Some(group) = group else {
        return traversal.resolved.filament_config_index(filament);
    };
    let layer_id = i32::try_from(layer_id).unwrap_or(i32::MAX);
    group
        .nozzle_for_filament(filament, layer_id)
        .map_or(0, |nozzle| {
            crate::options::process_filament_config_index(
                &traversal.resolved.views.full,
                nozzle.process(),
                filament,
            )
        })
}

pub(in crate::project_slice::gcode_emit) fn active_filament_config_index(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
) -> usize {
    let index = filament_config_index(
        traversal,
        state.layered_group.as_ref(),
        filament,
        state.config_layer,
    );
    log_missing_nozzle_group(state, filament, 5218);
    index
}

/// `GCode::get_nozzle_config_index` (`GCode.cpp:5083`, `Print.cpp:5155-5190`).
pub(in crate::project_slice::gcode_emit) fn nozzle_config_index(
    traversal: &PreparedPostClassicTraversal,
    group: Option<&LayeredNozzleGroupResult>,
    filament: usize,
    layer_id: usize,
) -> usize {
    let Some(group) = group else {
        return traversal.resolved.nozzle_config_index(filament);
    };
    let layer_id = i32::try_from(layer_id).unwrap_or(i32::MAX);
    group
        .nozzle_for_filament(filament, layer_id)
        .map_or(0, |nozzle| {
            crate::options::process_nozzle_config_index(
                &traversal.resolved.views.full,
                nozzle.process(),
            )
        })
}

fn active_nozzle_config_index(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
) -> usize {
    let index = nozzle_config_index(
        traversal,
        state.layered_group.as_ref(),
        filament,
        state.config_layer,
    );
    log_missing_nozzle_group(state, filament, 5168);
    index
}

fn log_missing_nozzle_group(state: &mut EmitState, filament: usize, line: i32) {
    let layer_id = i32::try_from(state.config_layer).unwrap_or(i32::MAX);
    let missing = state.nozzle_group_result_failed
        || state
            .layered_group
            .as_ref()
            .is_some_and(|group| group.nozzle_for_filament(filament, layer_id).is_none());
    if missing && state.missing_nozzle_group_logged.insert(filament) {
        state
            .saved_diagnostics
            .push(crate::SavedProjectDiagnostic::MissingNozzleGroup {
                filament,
                layer: layer_id,
                line,
            });
    }
}

fn apply_options(state: &mut EmitState, traversal: &PreparedPostClassicTraversal, filament: usize) {
    let filament_index = active_filament_config_index(state, traversal, filament);
    let process_index = active_nozzle_config_index(state, traversal, filament);
    let heads = HeadSlots {
        process: process_index,
        filament: filament_index,
        extruder: state.extruders.active_config_index(),
        live: state.extruders.active_physical(),
        travel: state.travel_head,
    };
    state.options = MotionOptions::from_traversal(traversal, filament, heads);
    // `set_extruder` does not re-apply m_config's object or region
    // config; restore the retained state at the writer's new nozzle
    // column instead of leaving the global defaults from `from_traversal`.
    if let Some(source_object_index) = state.motion_object
        && let Some(resolved) = traversal
            .resolved
            .objects
            .iter()
            .find(|object| object.source_object_index == source_object_index)
    {
        state.apply_resolved_object(traversal, resolved);
    }
    if let Some((object_index, region_index)) = state.active_region {
        if let Some(region) = traversal
            .objects
            .get(object_index)
            .and_then(|object| object.regions().get(region_index))
        {
            state.apply_region(traversal, object_index, region_index, &region.options);
        } else {
            state.reset_region(traversal);
        }
    } else {
        state.current_seam_gap = traversal.resolved.views.full.process.region.seam_gap;
    }
}

/// Sets `current_nozzle_id` and `current_hotend` to the filament's nozzle on
/// this layer (`GCode.cpp:1579-1582,11005-11009,11409-11414`).
pub(in crate::project_slice::gcode_emit) fn publish_head(
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
) {
    let is_bbl = traversal.resolved.is_bbl;
    let layer_id = i32::try_from(state.layer_chunk_index).unwrap_or(i32::MAX);
    let hotend = state.placeholder_hotend_id(is_bbl, filament, layer_id);
    let nozzle = state.placeholder_nozzle_id(filament, layer_id);
    state.current_hotend = hotend;
    state.current_nozzle_id = nozzle;
}

pub(in crate::project_slice::gcode_emit) fn toolchange(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
    custom: &str,
) -> bool {
    let suppress = !state.extruder_selected && state.template_context.imex_mode().is_parallel();
    select(state, traversal, filament);
    let runtime = &traversal.resolved.views.runtime_gcode;
    let is_bbl = super::super::tags::Tags::of(traversal).is_bbl();
    if !state.extruders.multiple() && (runtime.filament_diameter.0.len() <= 1 || is_bbl) {
        return false;
    }
    let prefix = prefix(traversal);
    let comment = if state.options.gcode_comments {
        " ; change extruder"
    } else {
        ""
    };
    let supplied = suppress || custom_changes_tool(custom, prefix, filament);
    let emitted = !supplied;
    if !supplied {
        let command = if is_bbl && !runtime.manual_filament_change.0 {
            format!("M1020 S{filament} H{}", state.current_nozzle_id)
        } else {
            format!("{prefix}{filament}")
        };
        output.extend_from_slice(format!("{command}{comment}\n").as_bytes());
    }
    // Forced reset_E clears private and shared positions, but not signed usage
    // or retraction (`Extruder.hpp:37`, `GCodeWriter.cpp:480–503`).
    if runtime.gcode_flavor.resets_absolute_e() {
        state.extruder.e_position = 0.0;
        state.extruder.private_e_position = 0.0;
        if !runtime.use_relative_e_distances.0 && !supplied {
            let comment = if state.options.gcode_comments {
                " ; reset extrusion distance"
            } else {
                ""
            };
            output.extend_from_slice(format!("G92 E0{comment}\n").as_bytes());
        }
    }
    emitted
}

/// `GCodeWriter::toolchange_prefix` (`GCodeWriter.cpp:793-800`), also the cooling buffer's
/// tool-change prefix (`CoolingBuffer.cpp:40`).
pub(in crate::project_slice::gcode_emit) fn prefix(
    traversal: &PreparedPostClassicTraversal,
) -> &'static str {
    let runtime = &traversal.resolved.views.runtime_gcode;
    if runtime.manual_filament_change.0 {
        "; MANUAL_TOOL_CHANGE T"
    } else {
        match runtime.gcode_flavor {
            crate::GCodeFlavor::MakerWare => "M135 T",
            crate::GCodeFlavor::Sailfish => "M108 T",
            _ => "T",
        }
    }
}

/// `nozzle_id_for_gcode_placeholder` (`GCode.cpp:241-247`) over the static
/// grouping result, published as global physical IDs in `filament_nozzle_map`.
pub(in crate::project_slice::gcode_emit) fn nozzle(map: &crate::OrcaInts, filament: usize) -> i64 {
    map.0.get(filament).map_or(-1, |id| i64::from(id.0))
}

/// Source scanner keeps the last parseable, line-leading prefix result
/// (`GCode.cpp:455–481`); parsing begins one byte after the prefix's start.
pub(in crate::project_slice::gcode_emit) fn custom_changes_tool(
    source: &str,
    prefix: &str,
    filament: usize,
) -> bool {
    let mut selected = false;
    for line in source.lines() {
        let line = line.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if !line.starts_with(prefix) {
            continue;
        }
        let number = line[1..].trim_start_matches(|c: char| c.is_ascii_whitespace());
        let digits = number.strip_prefix(['+', '-']).unwrap_or(number);
        let end = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        let Ok(tool) = digits[..end].parse::<u32>() else {
            continue;
        };
        let tool = if number.starts_with('-') {
            0_u32.wrapping_sub(tool)
        } else {
            tool
        };
        selected = tool as usize == filament;
    }
    selected
}
