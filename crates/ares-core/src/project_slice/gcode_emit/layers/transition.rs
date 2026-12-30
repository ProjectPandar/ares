//! The sequential by-object instance transition
//! (`GCode.cpp:4664–4716`): between the previous object's last layer
//! and the next object's first layer.

use super::super::{motion, tool_transition};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

/// The transition inputs beyond the writer state (`GCode.cpp:3309-3342`).
pub(in crate::project_slice::gcode_emit) struct Transition<'a> {
    pub(in crate::project_slice::gcode_emit) traversal: &'a PreparedPostClassicTraversal,
    pub(in crate::project_slice::gcode_emit) metadata: crate::GenerationMetadata,
    pub(in crate::project_slice::gcode_emit) first_layer_bounds:
        Option<super::super::footprint::FirstLayerBounds>,
    pub(in crate::project_slice::gcode_emit) finished_objects: usize,
    pub(in crate::project_slice::gcode_emit) initial_extruder: usize,
    pub(in crate::project_slice::gcode_emit) layer_num: i64,
    pub(in crate::project_slice::gcode_emit) max_layer_z: f64,
    pub(in crate::project_slice::gcode_emit) origin: [f64; 2],
    /// The live writer bed-temperature cache
    /// (`GCodeWriter::m_last_bed_temperature`, GCodeWriter.cpp:168-175):
    /// `set_bed_temperature` refreshes it even when the custom G-code
    /// suppresses the write.
    pub(in crate::project_slice::gcode_emit) bed_cache: &'a mut i32,
    pub(in crate::project_slice::gcode_emit) previous_boundary: Option<motion::OriginBoundary>,
    pub(in crate::project_slice::gcode_emit) label_inventory:
        &'a super::super::object::LabelInventory,
    pub(in crate::project_slice::gcode_emit) incoming_label_id: Option<u32>,
}

/// `GCode.cpp:4664–4716`: write the between-object block and report whether
/// the active filament changed outside the cooling stream.
pub(in crate::project_slice::gcode_emit) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    transition: Transition<'_>,
) -> Result<bool, crate::SliceError> {
    let Transition {
        traversal,
        metadata,
        first_layer_bounds,
        initial_extruder,
        layer_num,
        max_layer_z,
        origin,
        ..
    } = transition;
    // GCode.cpp:4664–4688: translate the outgoing wipe path before retracting.
    motion::set_origin(state, (origin[0], origin[1]));
    state.origin_boundary = transition.previous_boundary.clone();
    let changed_tool = state.extruders.active_id() != initial_extruder;
    if changed_tool {
        let settings = &traversal.resolved.views.full;
        if (state.tags.is_bbl() || settings.process.print.exclude_object.0)
            && settings.printer.gcode.support_object_skip_flush.0
            && let Some(label_id) = transition.incoming_label_id
        {
            state.filament_instances_code = transition
                .label_inventory
                .encode_skip_flush(std::iter::once(label_id))
                .map_err(|error| super::super::slicing_error(traversal, error.message().into()))?;
        }
        tool_transition::set_extruder(
            output,
            state,
            initial_extruder,
            tool_transition::Context {
                traversal,
                tool_ordering: None,
                metadata,
                first_layer_bounds,
                layer_num,
                print_z: traversal
                    .resolved
                    .views
                    .full
                    .process
                    .print
                    .initial_layer_print_height
                    .0,
                max_z: max_layer_z,
                temperature_override: None,
                defer_temp_wait: false,
                by_object: true,
            },
        )?;
        motion::travel_to_changed_tool_origin(output, state, max_layer_z)?;
    } else {
        motion::travel_to_same_tool_origin(output, state, max_layer_z)?;
    }
    state.x = state.offset.0;
    state.y = state.offset.1;
    state.last_scaled_position = (0, 0);
    state.last_position_defined = true;
    state.pending_start_position = None;
    state.positioned = true;
    // GCode.cpp:4692–4693: approach the first print point without the planner.
    state.avoid_crossing_disabled_once = true;
    restart_object(output, state, transition)?;
    Ok(changed_tool)
}

fn restart_object(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    Transition {
        traversal,
        metadata,
        first_layer_bounds,
        finished_objects,
        initial_extruder,
        bed_cache,
        ..
    }: Transition<'_>,
) -> Result<(), crate::SliceError> {
    // `GCode.cpp:4697–4698`: the placeholder parser carries
    // `current_object_idx` for the incoming object and later templates.
    state.current_object_idx = finished_objects;
    let settings = &traversal.resolved.views.full;
    let raw = &settings.printer.gcode.printing_by_object_gcode.0;
    let mut config = super::super::placeholders::base_config(
        traversal,
        metadata,
        (
            first_layer_bounds,
            state.first_layer_center,
            state.in_head_wrap_detect_zone,
        ),
        Some(&state.template_rng),
        (
            state.total_layer_count,
            state.writer_temperatures,
            state.initial_filaments.non_support(),
            state.filament_map_layers,
        ),
    )?;
    motion::refresh_writer_state(&mut config, state);
    let name = "printing_by_object_gcode";
    let rendered = match super::super::template::render_for_filament(
        raw,
        &mut config,
        initial_extruder,
        &mut state.template_context,
    )
    .and_then(|rendered| {
        motion::apply_writer_state(name, &config, &rendered, state).map(|()| rendered)
    }) {
        Ok(rendered) => rendered,
        Err(error) => {
            state.record_template_failure(name, &error);
            format!(
                "\n!!!!! Failed to process the custom G-code template {name}\n{error}!!!!! End of an error report for the custom G-code template {name}\n\n\n"
            )
        }
    };
    // `GCode.cpp:3337` (`_print_first_layer_bed_temperature`): the
    // first-layer bed temperature, skipped when the custom G-code already
    // sets it or the writer cache holds it (`set_bed_temperature`).
    // `GCodeWriter::set_bed_temperature` (`GCodeWriter.cpp:168-175`)
    // refreshes the writer cache even when the custom G-code suppresses
    // the write, so the NEXT object's transition compares against the
    // live value (the native skips object 2's M140 because object 1's
    // second layer already wrote it).
    let flavor = settings.printer.gcode.gcode_flavor;
    let include_g10 = flavor == crate::GCodeFlavor::RepRapFirmware;
    let bed_set_by_gcode = machine_sets_temperature(&rendered, &["M140", "M190"], false);
    let bed_temperature = super::super::machine::first_layer_bed_temperature(
        traversal,
        initial_extruder,
        state.initial_filaments.first_layer_tools(),
    );
    if bed_temperature != *bed_cache {
        // No `> 0` guard on the bed path: `set_bed_temperature` emits
        // M140 S0 when the cache holds a nonzero value (the nozzle path
        // keeps its own `temp > 0` gate, `GCode.cpp:4058-4064`).
        if !bed_set_by_gcode {
            output.extend_from_slice(
                format!("M140 S{bed_temperature} ; set bed temperature\n").as_bytes(),
            );
        }
        *bed_cache = bed_temperature;
    }
    // GCode.cpp:5581–5613: restart temperatures cover the print-wide
    // tool set, with the standby adjustment on inactive tools.
    let nozzle_set_by_gcode = machine_sets_temperature(&rendered, &["M104", "M109"], include_g10);
    if !nozzle_set_by_gcode {
        let single_extruder_multi_material = traversal
            .resolved
            .views
            .runtime_gcode
            .single_extruder_multi_material
            .0;
        let ooze_prevention = settings.process.print.ooze_prevention.0;
        let multiple_extruders = state.extruders.multiple() && !single_extruder_multi_material;
        if single_extruder_multi_material {
            let fi = motion::tool_selection::active_filament_config_index(
                state,
                traversal,
                initial_extruder,
            );
            write_nozzle_temperature(
                output,
                &settings.printer.gcode,
                super::super::machine::initial_layer_nozzle_temperature(settings, fi),
                multiple_extruders.then_some(initial_extruder),
            );
        } else {
            for tool in state.extruders.ids().to_vec() {
                let fi =
                    motion::tool_selection::active_filament_config_index(state, traversal, tool);
                let temperature = ooze_adjusted(
                    settings,
                    super::super::machine::initial_layer_nozzle_temperature(settings, fi),
                    tool,
                    initial_extruder,
                    ooze_prevention,
                );
                write_nozzle_temperature(
                    output,
                    &settings.printer.gcode,
                    temperature,
                    multiple_extruders.then_some(tool),
                );
            }
        }
    }
    // `GCodeOutputStream::writeln` (`GCode.cpp:6266-6270`): nothing for an
    // empty rendered template, otherwise exactly one trailing newline.
    if !rendered.is_empty() {
        output.extend_from_slice(rendered.as_bytes());
        if !rendered.ends_with('\n') {
            output.push(b'\n');
        }
    }
    Ok(())
}

fn write_nozzle_temperature(
    output: &mut Vec<u8>,
    printer: &crate::PrinterGCodeSourceOptions,
    temperature: i32,
    tool: Option<usize>,
) {
    if temperature > 0 {
        super::super::temperature::append_logical(output, printer, temperature as u32, false, tool);
    }
}

/// The ooze-prevention standby adjustment
/// (`GCode.cpp:4087-4094`: the configured idle temperature wins over the
/// standby delta).
fn ooze_adjusted(
    settings: &crate::ProjectSettings,
    temperature: i32,
    tool: usize,
    initial_extruder: usize,
    ooze_prevention: bool,
) -> i32 {
    if !(ooze_prevention && tool != initial_extruder) {
        return temperature;
    }
    let idle = settings
        .filament
        .print
        .idle_temperature
        .0
        .get(tool)
        .map(|value| value.0)
        .unwrap_or(0);
    if idle != 0 {
        idle
    } else {
        temperature + settings.process.print.standby_temperature_delta.0
    }
}

/// `custom_gcode_sets_temperature` (`GCode.cpp:6212-6240`): whether the
/// rendered custom G-code already controls the temperature with the given
/// M-codes.
fn machine_sets_temperature(gcode: &str, codes: &[&str], include_g10: bool) -> bool {
    gcode.lines().any(|line| {
        let trimmed = line.trim_start();
        codes.iter().any(|code| trimmed.starts_with(code))
            || (include_g10 && trimmed.starts_with("G10") && trimmed.contains('S'))
    })
}
