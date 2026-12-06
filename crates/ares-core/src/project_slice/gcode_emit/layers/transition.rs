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
    let changed_tool = state.extruders.active_id() != initial_extruder;
    if changed_tool {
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
        motion::travel_to_changed_tool_origin(output, state, max_layer_z);
    } else {
        same_tool_origin_travel(output, state, max_layer_z);
    }
    state.x = state.offset.0;
    state.y = state.offset.1;
    state.last_scaled_position = (0, 0);
    state.last_position_defined = true;
    state.positioned = true;
    // GCode.cpp:4692–4693: approach the first print point without the planner.
    state.avoid_crossing_disabled_once = true;
    restart_object(output, state, transition)?;
    Ok(changed_tool)
}

fn same_tool_origin_travel(output: &mut Vec<u8>, state: &mut motion::EmitState, max_layer_z: f64) {
    motion::tower::transition_retract(output, state);
    let lift_z = max_layer_z + state.options.z_hop;
    // GCode.cpp:4689 uses the non-forced lift; on a belt the writer maps
    // a logical Z move to full machine XYZ (GCodeWriter.cpp:1156–1195).
    motion::tower::writer_z(output, state, lift_z, "", state.belt.is_none());
    // `GCode.cpp:3327` runs `GCode::travel_to` (GCode.cpp:7350) for the
    // origin move: it selects the travel acceleration/jerk BEFORE the
    // retraction handling and the hop.
    motion::begin_path_travel(output, state, "", f64::INFINITY);
    // `GCode.cpp:7432-7462`: the retraction handling fires before the
    // label flush (:7465). The extruder is already retracted (the block's
    // own `retract()` did it), so the E part is a no-op, but the lift
    // still runs through `lazy_lift` (GCodeWriter.cpp:626-648) — and its
    // materialization point splits on vase mode:
    //
    // * spiral vase materializes instantly inside the retraction
    //   (`spiral_vase=true` → `_travel_to_z` "lift Z") — before the label
    //   flush; then `travel_to_xyz` branch 3 (GCodeWriter.cpp:785+) takes
    //   the finished object's nominal Z as the destination (`z ==
    //   DBL_MAX ? m_nominal_z`, GCode.cpp:7483) and the combined move
    //   cancels the lift (the native `G1 Z7 F42000` / `G1 X50 Y40 Z6.2
    //   F42000`), so the incoming instance's first-path travel performs
    //   its own entry hop pair.
    // * otherwise the lift defers once inside the block's own retract
    //   (`GCode.cpp:3308` `transition_retract` → `lazy_lift`,
    //   GCodeWriter.cpp:626-648, band checked at that moment's
    //   `m_pos.z()`); the travel never re-evaluates the band — it only
    //   consumes `m_to_lift`. With a deferral queued, `travel_to_xyz`
    //   branch 1 (GCodeWriter.cpp:700-737) raises the destination to
    //   `m_pos(2) + m_to_lift`, materializes the slop `G1 Z4.8 F9000 ;
    //   normal lift Z` and travels there — the arrival keeps the nozzle
    //   lifted (`m_lifted = z_hop`), so the incoming instance's first
    //   travel descends in the combined move without a new hop. With
    //   none queued (e.g. the retract's `m_pos.z()` sat outside the
    //   `retract_lift_above/below` band), the travel takes the
    //   nominal-Z destination like the vase branch.
    let hop_z = state.writer_z.unwrap_or(lift_z) + state.options.z_hop;
    // `GCode.cpp:3322`: forward the sequential origin travel description.
    let mut comment = if state.options.gcode_comments {
        " ; move to origin position for next object"
    } else {
        ""
    };
    let mut feedrate_z = state.layer_z;
    let destination_z;
    if state.spiral_vase {
        motion::tower::writer_z(output, state, hop_z, "lift Z", true);
        // GCode.cpp:7466-7467 consumes pending labels after the
        // retraction handling, before the travel move.
        motion::append_object_start(output, state);
        destination_z = state.layer_z;
        // Branch 3 ends at the nominal Z with the lift cancelled
        // (`m_lifted = 0`, GCodeWriter.cpp:810-815).
        state.lifted = false;
        state.lifted_amount = 0.0;
    } else {
        // GCode.cpp:7466-7467 consumes pending labels before the
        // deferred lift materializes in the travel's branch 1. The defer
        // decision itself happened once inside the block's retract
        // (`transition_retract` → `schedule_normal`, gated by
        // `is_allowed_at` at that writer z) — the travel only consumes
        // `m_to_lift`: queued → branch 1 hop, absent → nominal Z.
        motion::append_object_start(output, state);
        if state.pending_lift.is_some() {
            motion::tower::writer_z(output, state, hop_z, "normal lift Z", true);
            destination_z = hop_z;
            // Branch 1 keeps the arrival lifted (`m_lifted = z_hop`,
            // GCodeWriter.cpp:701-710).
            state.lifted = true;
            state.lifted_amount = state.options.z_hop;
        } else if state.belt.is_some() && !motion::tower::will_move_z(state, state.layer_z) {
            // The writer takes its XY path at the live Z without the travel comment.
            motion::tower::update_belt_lift(state, state.layer_z);
            destination_z = state.writer_z.unwrap_or(state.layer_z);
            feedrate_z = destination_z;
            comment = "";
        } else {
            // No deferred lift: `travel_to_xyz` keeps the finished
            // object's nominal Z (`z == DBL_MAX ? m_nominal_z`,
            // GCode.cpp:7483) and the arrival cancels the lift.
            destination_z = state.layer_z;
            state.lifted = false;
            state.lifted_amount = 0.0;
        }
    }
    let feedrate = motion::tower::transition_feedrate(state, feedrate_z);
    let words = state.xy_words(
        state.offset,
        Some(destination_z),
        state.configured_precision(),
    );
    output.extend_from_slice(
        format!(
            "G1 {words} F{}{comment}\n",
            motion::tower::format_feedrate(feedrate)
        )
        .as_bytes(),
    );
    state.current_feedrate = feedrate;
    // The move's destination is the live writer Z in both branches.
    state.record_z(destination_z);
    state.template_lifted = false;
    // `GCode.cpp:3316-3326`: the block's explicit retract precedes the
    // origin travel — the deferred slot is consumed by it, not re-fired
    // on the incoming instance's first travel.
    state.pending_lift = None;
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
    // `current_object_idx` while processing printing_by_object_gcode.
    let settings = &traversal.resolved.views.full;
    let raw = &settings.printer.gcode.printing_by_object_gcode.0;
    let mut config = super::super::placeholders::base_config(
        traversal,
        metadata,
        (first_layer_bounds, state.first_layer_center),
        Some(&state.template_rng),
        (state.total_layer_count, state.writer_temperatures),
    )?;
    motion::refresh_writer_state(&mut config, state);
    config.insert(
        "current_object_idx",
        super::super::value::Value::Integer(finished_objects as i64),
    );
    let name = "printing_by_object_gcode";
    let rendered = match super::super::template::render(
        raw,
        &mut config,
        &mut state.template_context,
    ) {
        Ok(rendered) => {
            motion::invalidate_after_custom_gcode(&rendered, state);
            rendered
        }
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
            write_nozzle_temperature(
                output,
                &settings.printer.gcode,
                super::super::machine::initial_layer_nozzle_temperature(settings, initial_extruder),
                multiple_extruders.then_some(initial_extruder),
            );
        } else {
            for &tool in state.extruders.ids() {
                let temperature = ooze_adjusted(
                    settings,
                    super::super::machine::initial_layer_nozzle_temperature(settings, tool),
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
