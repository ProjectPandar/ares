// Source boundary: OrcaSlicer v2.4.2 `GCode.cpp:310-358, 7400-7448` and
// `GCodeWriter.cpp` retract, wipe, and spiral-lift motion.

mod lift;
mod retract_core;
mod unretract;
pub(super) use unretract::{unlift, unretract, unretract_with_extra};

mod wipe_execute;
mod wipe_path;
mod wipe_sequence;
pub(in crate::project_slice::gcode_emit) use retract_core::makerware_extruder_off;
pub(super) use retract_core::plain_retract;
pub(in crate::project_slice::gcode_emit) use wipe_sequence::gcode_comment;
pub(in crate::project_slice::gcode_emit) use wipe_sequence::reset_e;
pub(super) use wipe_sequence::retract_and_wipe;
pub(in crate::project_slice::gcode_emit) use wipe_sequence::{
    retract_and_wipe_suppressed_tail, wipe_only_retract,
};
use wipe_sequence::{retract_and_wipe_with, retract_sequence_due, wipe_eligible};

use super::{EmitState, arc};
pub(in crate::project_slice::gcode_emit::motion) use lift::append_spiral_vase;
pub(in crate::project_slice::gcode_emit) use lift::auto_lift_type;
pub(in crate::project_slice::gcode_emit) use lift::schedule_retract_tail;
pub(in crate::project_slice::gcode_emit) use lift::z_feedrate_at as lift_z_feedrate_at;
pub(super) use lift::{
    EPSILON, emit_pending as emit_pending_lift, is_allowed_at as lift_is_allowed_at,
    mode_for as lift_mode_for, schedule_normal, schedule_tower_approach,
    z_feedrate as lift_z_feedrate,
};

/// Firmware retraction substitutes a fixed `1.0` retract length
/// (`GCodeWriter.cpp:1027-1037` `_retract` firmware branch) — the
/// configured `retraction_length` is irrelevant to the
/// already-retracted top-up decision.
pub(in crate::project_slice::gcode_emit) fn effective_retraction_length(state: &EmitState) -> f64 {
    if state.options.use_firmware_retraction {
        1.0
    } else {
        state.options.retraction_length
    }
}

pub(in crate::project_slice::gcode_emit::motion) fn stores_restart_extra(
    state: &EmitState,
    length: f64,
) -> bool {
    state.options.use_firmware_retraction || length > EPSILON
}

/// The sequential by-object transition retract: `m_enable_cooling_markers
/// = false` (`GCode.cpp:3308`) strips the `;_WIPE` marker from the wipe,
/// and `GCode::retract()` (`GCode.cpp:4687,10890-10895`) delegates to
/// `GCodeWriter::lazy_lift(NormalLift, m_spiral_vase != nullptr)`.
pub(in crate::project_slice::gcode_emit) fn transition_retract(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    wipe_sequence::retract_and_wipe_with(output, state, false);
    if state.spiral_vase && state.lifted_amount <= 0.0 && state.pending_lift.is_none() {
        lift::append_spiral_vase(output, state);
    } else {
        schedule_normal(state);
    }
    state.extruder.retracted = true;
}

/// GCode.cpp:10600–10601: the incoming origin travel's retract is not cooled.
pub(super) fn retract_for_origin_travel(output: &mut Vec<u8>, state: &mut EmitState) {
    let suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert;
    wipe_sequence::retract_and_wipe_impl(output, state, false, suppressed_tail, false);
    state.extruder.retracted = state.extruder.retracted_amount > 0.0;
    lift::schedule_retract_tail(output, state);
}

/// `append_tcr`: retract(toolchange, false, configured lift, true).
pub(in crate::project_slice::gcode_emit) fn retract_for_type1(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    toolchange: bool,
) {
    let suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert;
    wipe_sequence::retract_and_wipe_impl(output, state, true, suppressed_tail, toolchange);
    state.extruder.retracted = state.extruder.retracted_amount > 0.0;
    if lift::enforce_allows_lift(state) {
        lift::append_eager(output, state, toolchange);
    }
}

pub(super) fn retract_and_lift(output: &mut Vec<u8>, state: &mut EmitState) {
    retract_and_wipe(output, state);
    if state.spiral_vase {
        lift::append_spiral_vase(output, state);
    } else {
        lift::schedule(state, false);
    }
    state.extruder.retracted = true;
}

/// `GCode::set_extruder`'s `retract(true, false)` and unconditional
/// `m_wipe.reset_path()` (`GCode.cpp:7751–7755`).
pub(in crate::project_slice::gcode_emit) fn retract_for_toolchange(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    cooling_marker: bool,
) {
    if state.extruder_selected {
        let suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert;
        wipe_sequence::retract_and_wipe_impl(output, state, cooling_marker, suppressed_tail, true);
        state.extruder.retracted = state.extruder.retracted_amount > 0.0;
        if state.spiral_vase {
            lift::append_spiral_vase_toolchange(output, state);
        } else {
            lift::schedule_for_toolchange(state);
        }
    }
    state.wipe_path.clear();
    state.wipe_start = None;
}

/// Mandatory `retract(false, false, SpiralLift, true)` before custom change
/// processing (`GCode.cpp:7957`), independent of the configured hop type.
pub(in crate::project_slice::gcode_emit) fn retract_for_custom_toolchange(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    if !state.extruder_selected {
        return;
    }
    let suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert;
    wipe_sequence::retract_and_wipe_impl(output, state, false, suppressed_tail, false);
    state.extruder.retracted = state.extruder.retracted_amount > 0.0;
    if lift::enforce_allows_lift(state) {
        // `GCode.cpp:11348`: the custom change retract prepends SpiralLift
        // regardless of the outgoing filament's configured hop.
        let previous = state.outgoing_lift_mode.replace(super::LiftMode::Spiral);
        lift::append_eager(output, state, false);
        state.outgoing_lift_mode = previous;
    }
}

pub(in crate::project_slice::gcode_emit) fn retract_for_print_end(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    // Upstream `m_writer.retract()` runs regardless of the retracted flag
    // (`GCode.cpp:7672`), so `m_restart_extra` is (re)assigned even on a
    // no-op retract (`Extruder.cpp:77`).
    if stores_restart_extra(state, effective_retraction_length(state)) {
        state.extruder.restart_extra = state.options.retract_restart_extra;
    }
    if retract_sequence_due(state) {
        retract_and_wipe_with(output, state, false);
        state.extruder.retracted = true;
    } else {
        makerware_extruder_off(output, state);
    }
    // `reset_e` runs unconditionally after the retract/wipe block
    // (`GCode.cpp:7674`), independent of whether anything retracted.
    reset_e(output, state, false);
    if state.spiral_vase {
        lift::append_spiral_vase(output, state);
    }
    state.pending_layer_retract = false;
}

/// `GCode.cpp:470-475`: the last wipe of the print emits no `;_WIPE` cooling
/// marker — no later cooling pass runs to clean it (print-end retraction
/// happens after the final layer flushes).
pub(super) fn retract_for_timelapse(output: &mut Vec<u8>, state: &mut EmitState) {
    if stores_restart_extra(state, effective_retraction_length(state)) {
        state.extruder.restart_extra = state.options.retract_restart_extra;
    }
    if retract_sequence_due(state) {
        retract_and_wipe(output, state);
        state.extruder.retracted = true;
    } else {
        makerware_extruder_off(output, state);
    }
    reset_e(output, state, false);
    // GCode.cpp:7674-7704 lifts even when retraction is already complete.
    let needs_lift = state.options.retraction_length > 0.0 || state.options.use_firmware_retraction;
    if needs_lift && lift::enforce_allows_lift(state) {
        lift::append_eager(output, state, false);
    }
}

/// `retract(false, false, auto_lift_type, true)` for the wrapping-detection
/// insert (`GCode.cpp:5282/5303`): upstream `retract()` re-emits the wipe
/// only while a wipe path is stored and `Extruder::retract` adds just the
/// missing length (`std::max(0., length - m_retracted)`,
/// `Extruder.cpp:77-84`) — when the layer-change retract already consumed
/// both, only the eager lift is emitted. The lift itself always runs
/// (`needs_lift && can_lift` → `eager_lift`, `GCode.cpp:7693-7696`).
pub(super) fn retract_for_wrapping(output: &mut Vec<u8>, state: &mut EmitState) {
    if stores_restart_extra(state, effective_retraction_length(state)) {
        state.extruder.restart_extra = state.options.retract_restart_extra;
    }
    if retract_sequence_due(state) {
        retract_and_wipe(output, state);
        state.extruder.retracted = true;
    } else {
        makerware_extruder_off(output, state);
    }
    reset_e(output, state, false);
    // The `needs_lift && can_lift` guards of the parent retract
    // (`GCode.cpp:7680-7703`) still apply to the wrap insert's eager lift:
    // `needs_lift` requires a nonzero retraction length or firmware
    // retraction, and `can_lift` honors `retract_lift_enforce`.
    let needs_lift = state.options.retraction_length > 0.0 || state.options.use_firmware_retraction;
    if needs_lift && lift::enforce_allows_lift(state) {
        lift::append_eager(output, state, false);
    }
}

/// Non-BBL printers defer the layer-change retraction to after the next
/// layer marker block (`GCode.cpp` change_layer: the wipe lands between
/// the rendered `before_layer_change_gcode` and the cooling fan marker,
/// the lift after it).
/// `GCode.cpp:5692-5697`: `change_layer` retracts straight from the
/// config predicate (`retract_when_changing_layer && will_move_z`) —
/// there is no pending state to lose, and the stored wipe path survives
/// the layer change (`:5713-5715`), so the boundary flush decides from
/// config state, not a flag the tool transition clears
/// (`tool_transition/change.rs` resets `positioned`, disarming the
/// pending-flag arming under wiping overrides).
pub(in crate::project_slice::gcode_emit) fn flush_pending_retract_wipe(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    will_move_z: bool,
) {
    let change_layer_retract = state.options.retract_when_changing_layer && will_move_z;
    // `GCode.cpp:6732-6735, 8466-8470, 10860-10862`: `change_layer` runs before
    // `m_layer` advances, so layer 0 -> 1 keeps `on_first_layer()` true and
    // suppresses the trailing `m_writer.retract()` for Hilbert bottoms.
    let suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert;
    // Upstream `retract()` assigns `m_restart_extra` even when the extruder
    // is already retracted (`Extruder.cpp:77`), unless the trailing call is
    // suppressed.
    if change_layer_retract
        && !suppressed_tail
        && stores_restart_extra(state, effective_retraction_length(state))
    {
        state.extruder.restart_extra = state.options.retract_restart_extra;
    }
    if change_layer_retract
        && (retract_sequence_due(state)
            || state.options.gcode_flavor == crate::GCodeFlavor::MakerWare)
    {
        wipe_sequence::retract_and_wipe_impl(output, state, true, suppressed_tail, false);
        state.extruder.retracted = if suppressed_tail {
            state.extruder.retracted_amount > 0.0
        } else {
            true
        };
    }
    if change_layer_retract {
        reset_e(output, state, false);
    }
}

pub(in crate::project_slice::gcode_emit) fn flush_pending_retract_lift(
    _output: &mut Vec<u8>,
    state: &mut EmitState,
    writer_z: f64,
    will_move_z: bool,
) {
    let suppressed_tail = state.on_first_layer && state.options.bottom_surface_pattern_hilbert;
    // Same `change_layer` gate as the wipe flush (`GCode.cpp:5693`).
    if state.pending_layer_retract
        && will_move_z
        && !suppressed_tail
        && stores_restart_extra(state, effective_retraction_length(state))
    {
        state.extruder.restart_extra = state.options.retract_restart_extra;
    }
    if state.pending_layer_retract
        && will_move_z
        && state.extruder.retracted_amount < effective_retraction_length(state)
    {
        lift::schedule_at(state, true, writer_z);
        if !suppressed_tail {
            state.extruder.retracted = true;
        }
    }
    state.pending_layer_retract = false;
}

/// Mirrors `GCode.cpp:5205-5210`: the BBL non-traditional layer-start
/// fires `retract()` at EVERY change regardless of the pending flag
/// (labeled layers never arm it); `Extruder::retract` still emits
/// nothing once fully retracted.
pub(in crate::project_slice::gcode_emit) fn flush_pending_retract_eager_forced(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    flush_pending_retract_eager_with(output, state, true);
}

fn flush_pending_retract_eager_with(output: &mut Vec<u8>, state: &mut EmitState, force: bool) {
    // Upstream calls `retract()` regardless of the retracted flag — the
    // restart-extra assignment happens even on a no-op
    // (`Extruder.cpp:77`); only a nozzle already at FULL retraction
    // skips the E move.
    if (force || state.pending_layer_retract)
        && stores_restart_extra(state, effective_retraction_length(state))
    {
        state.extruder.restart_extra = state.options.retract_restart_extra;
    }
    if force || state.pending_layer_retract {
        // The forced `retract()` runs its wipe whenever a stored path is
        // eligible — upstream keeps the previous layer's wipe path alive
        // across `change_layer` (`GCode.cpp:5713-5715`) even when the
        // remaining E distance is zero (`GCode.cpp:7659-7674`).
        let mut retracted = false;
        if force {
            if wipe_eligible(state) {
                retract_and_wipe(output, state);
                retracted = true;
            } else if state.extruder.retracted_amount < effective_retraction_length(state) {
                // No stored wipe path (`GCode.cpp:5205-5210`); the plain
                // retraction emits the remaining length.
                plain_retract(output, state);
                retracted = true;
            }
            state.extruder.retracted = true;
        } else if retract_sequence_due(state) {
            retract_and_wipe(output, state);
            state.extruder.retracted = true;
            retracted = true;
        }
        if !retracted {
            makerware_extruder_off(output, state);
        }
    }
    if force || state.pending_layer_retract {
        // `reset_e` runs unconditionally after every `retract()` call
        // (`GCode.cpp:7674`) — a fully-retracted nozzle still clears the
        // counter the template assignments may have left behind.
        reset_e(output, state, false);
    }
    state.pending_layer_retract = false;
    // The eager lift supersedes any lift that the deferred path scheduled
    // for the layer's first travel.
    state.pending_lift = None;
    if state.extruder.retracted && lift::enforce_allows_lift(state) {
        lift::append_eager(output, state, false);
    }
}

/// Defer the layer-change hop: upstream's `change_layer` retract runs
/// `maybe_zlift` (`GCodeWriter.cpp:626-648`) and `m_to_lift` survives into
/// the new layer's first travel, which raises to layer+hop and descends.
pub(in crate::project_slice::gcode_emit) fn defer_layer_change_lift(state: &mut EmitState) {
    // Upstream `change_layer` retracts while the writer still sits at the
    // previous layer's z (`GCode.cpp:5693-5706` before the z move), so the
    // `retract_lift_above/below` gate evaluates at that z, not the new
    // layer's (`GCodeWriter.cpp:633-639`). `schedule_at` itself applies
    // the parent's `needs_lift` guard (`GCode.cpp:7678`).
    let writer_z = state.writer_z.map_or(state.layer_z, f64::from);
    lift::schedule_at(state, true, writer_z);
}
