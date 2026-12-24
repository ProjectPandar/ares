//! The post-travel z re-statement (`GCode.cpp:6381-6386`) plus the
//! retracted-path descent of an eager-lifted nozzle.

use crate::project_slice::gcode_emit::motion::{EmitState, travel};

/// `GCodeWriter::_travel_to_z` emission for the re-state lines
/// (`GCodeWriter.cpp:824` callers): emits `G1 Z<z> F<lift feed>` plus
/// the comment, latches the feedrate, and records the writer z.
fn emit_z_restate(output: &mut Vec<u8>, state: &mut EmitState, z: f64, comment: &str) {
    let z_feedrate = travel::lift_z_feedrate_at(state, z);
    output.extend_from_slice(
        format!(
            "G1 {} F{}{comment}\n",
            state.z_words(z),
            state.feedrate.format(z_feedrate)
        )
        .as_bytes(),
    );
    state.current_feedrate = z_feedrate;
    state.record_z(z);
}

pub(super) struct RestateContext {
    pub(super) is_sloped: bool,
    pub(super) contour_z: Option<f64>,
    pub(super) undefined_at_entry: bool,
    pub(super) need_change_layer_lift_z: bool,
    pub(super) slope_needs_z_travel: bool,
    pub(super) travel_set_layer_z: bool,
    pub(super) restate_if_undefined: bool,
}

pub(super) fn restate(output: &mut Vec<u8>, state: &mut EmitState, context: RestateContext) {
    let RestateContext {
        is_sloped,
        contour_z,
        undefined_at_entry,
        need_change_layer_lift_z,
        slope_needs_z_travel,
        travel_set_layer_z,
        restate_if_undefined,
    } = context;
    // `GCode.cpp:9377-9382`: after the first-point travel, Native forces
    // `travel_to_z(m_nominal_z)` when the position was undefined at entry
    // or the change-layer flag is still live; the signal arm preserves
    // main's combined-XYZ restatement shapes bit-for-bit. The condition
    // is upstream's verbatim: `slope_need_z_travel` defaults false and is
    // set only for non-flat sloped paths (`GCode.cpp:9355-9360`), and
    // spiral travel clears the flag in the shared `travel_to_xyz`
    // branches (the spiral branch at `GCode.cpp:10640` is disabled).
    // It runs before the contour reset (`GCode.cpp:9396-9401`), which then
    // finds the writer at the nominal Z and stays silent.
    let flag_restate = !slope_needs_z_travel && (undefined_at_entry || need_change_layer_lift_z);
    if (undefined_at_entry && restate_if_undefined) || flag_restate {
        let z_comment = if undefined_at_entry {
            travel::gcode_comment(state, " ; ensure Z matches planned layer height")
        } else {
            travel::gcode_comment(state, "")
        };
        emit_z_restate(output, state, state.layer_z, z_comment);
        // Forced travel_to_z cancels the lift (GCodeWriter.cpp:824).
        state.lifted = false;
        state.lifted_amount = 0.0;
        state.template_lifted = false;
    }
    // `GCode.cpp:6396-6400`: for a non-contoured, non-sloped path, any
    // drift between the writer Z and the nominal layer Z (e.g. a
    // role-change hook assigning `position[2]`) is restored with a
    // forced `travel_to_z(m_nominal_z)` — which also clears the
    // outstanding lift (`m_lifted = 0`, `GCodeWriter.cpp:824`).
    let current_z = state.writer_z.unwrap_or(state.layer_z);
    let precision = state.configured_precision();
    // The reset also clears `m_lifted`; when a retraction is still pending
    // the lifted descend below lands at the same Z with the upstream
    // marker — suppress the double reset only for that combined case. A
    // lift WITHOUT retraction (timelapse `G1 Z`) has no later descend, so
    // the reset must run to restore `m_nominal_z` (`GCode.cpp:6396-6400`).
    let suppressed =
        state.extruder.retracted && (state.lifted_amount > 0.0 || state.template_lifted);
    // `GCode.cpp:6396-6401`: sloped paths never enter the post-contour
    // nominal-Z reset, including slope ends with constant Z ratios.
    if !is_sloped
        && contour_z.is_none()
        && !suppressed
        && precision.quantize_xyz(current_z) != precision.quantize_xyz(state.layer_z)
    {
        let reset_comment = travel::gcode_comment(state, " ; reset Z after contouring");
        emit_z_restate(output, state, state.layer_z, reset_comment);
        // `travel_to_z` cancels `m_lifted` (`GCodeWriter.cpp:824`) — a
        // template-assigned lift is equally cleared since the writer Z is
        // authoritative again.
        state.lifted = false;
        state.lifted_amount = 0.0;
        state.template_lifted = false;
    }
    // GCode.cpp:6389-6394: synchronize the path's first contour Z before unretract.
    if let Some(z) = contour_z {
        if precision.quantize_xyz(z)
            != precision.quantize_xyz(state.writer_z.unwrap_or(state.layer_z))
        {
            let comment = travel::gcode_comment(state, " ; set Z for contouring");
            emit_z_restate(output, state, z, comment);
            state.lifted_amount = 0.0;
        }
        state.scarf_z = Some(z);
    }
    // Upstream calls `unretract()` unconditionally before every
    // extrusion (`GCode.cpp:6407-6408`), and `unretract` runs `unlift()`
    // independently of the E restoration (`GCode.hpp:255`,
    // `GCodeWriter.cpp:1084-1092`) — a template that cleared
    // `e_retracted` after the lift was scheduled must still descend.
    {
        if is_sloped || contour_z.is_some() {
            // `GCode.cpp:6407-6408`, `GCodeWriter.cpp:1084-1092`: the
            // sloped descent is writer unlift, with Z = m_pos.z - m_lifted,
            // not a forced reset to the path's requested slope start.
            travel::unlift(output, state);
            state.scarf_z = state.writer_z;
        } else if state.lifted_amount > 0.0 && !travel_set_layer_z {
            let z = state.layer_z;
            // `_extrude` re-states Z: on the print's first extrusion
            // (`_last_pos_undefined`) the comment is "ensure Z matches planned
            // layer height" (`GCode.cpp:6382`); otherwise the post-contour
            // reset uses "reset Z after contouring" (`GCode.cpp:6399`).
            let reset_comment = if undefined_at_entry {
                " ; ensure Z matches planned layer height"
            } else {
                " ; reset Z after contouring"
            };
            let reset_comment = travel::gcode_comment(state, reset_comment);
            emit_z_restate(output, state, z, reset_comment);
            state.scarf_z = None;
        }
        travel::unretract(output, state);
        state.lifted = false;
        state.lifted_amount = 0.0;
        state.template_lifted = false;
        // `unlift()` also clears the deferred-lift slot
        // (`GCodeWriter.cpp:1084-1092` `m_to_lift = 0`) — a pending hop
        // must not survive into a later unrelated travel when the
        // approach path itself was skipped by a template position
        // write-back.
        state.pending_lift = None;
    }
}
