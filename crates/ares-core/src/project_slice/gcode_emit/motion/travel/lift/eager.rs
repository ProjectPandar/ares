use super::{
    EmitState, LiftMode, append_spiral, height_is_allowed_at, is_allowed_at, mode::auto_lift_mode,
    z_feedrate, z_feedrate_at,
};

pub(in crate::project_slice::gcode_emit::motion) fn append_eager(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    toolchange: bool,
) {
    // Upstream `eager_lift` (`GCodeWriter.cpp:652-681`) gates and targets
    // the CURRENT writer position `m_pos.z()` — a second eager lift stacks
    // on the already-raised z, not the nominal layer z (`0.6` then `1.0`,
    // not `0.6` twice). `writer_z` carries the last emitted Z; before any
    // Z move it falls back to the layer z (the writer position).
    // `needs_lift` (`GCode.cpp:7678-7681,7693-7696`): eager lifts only
    // exist under a real retraction — a retracted flag set by the
    // wrapping insert with zero retraction length must not produce a hop.
    if !toolchange
        && state.options.retraction_length <= 0.0
        && !state.options.use_firmware_retraction
    {
        return;
    }
    let current_z = state.writer_z.map_or(state.layer_z, f64::from);
    // Skip rather than defer unknown-position belt lifts (`GCodeWriter.cpp:967–976`).
    let skip_unknown_belt_lift = state.belt.is_some() && !state.positioned;
    let mode = auto_lift_mode(state);
    if skip_unknown_belt_lift
        || state.options.z_hop <= 0.0
        || !height_is_allowed_at(state, current_z)
    {
        // A lift of zero still replaces the recorded one (`GCodeWriter.cpp:975-976`).
        state.lifted_amount = 0.0;
        state.lifted = false;
        state.pending_lift = None;
        return;
    }
    let raised_z = current_z + state.options.z_hop;
    // `GCodeWriter::eager_lift`: the spiral form requires a known-clear
    // position; unmapped Cartesian travel can fall back to a Z-only lift.
    // `process_layer` maps Auto, Spiral AND
    // Slope hop types onto SpiralLift for the layer-chunk retract
    // (`GCode.cpp:4657-4660`), so the BBL eager layer-start lift takes the
    // spiral form for all three.
    if state.belt.is_none()
        && mode == LiftMode::Spiral
        && state.options.travel_slope_radians > 0.0
        && state.positioned
    {
        let radius = state.options.z_hop
            / (std::f64::consts::TAU * state.options.travel_slope_radians.atan());
        let center = (
            state.x - state.xy_offset.0 + radius,
            state.y - state.xy_offset.1,
        );
        if state.spiral_lift_fits_printable_area(center, radius) {
            append_spiral(output, state, raised_z, radius, 0.0);
        } else {
            append_linear(output, state, raised_z, " ; normal lift Z");
        }
    } else {
        append_linear(output, state, raised_z, " ; normal lift Z");
    }
    state.record_z(raised_z);
    state.lifted = true;
    // `eager_lift` stores the configured hop (`m_lifted = target_lift`,
    // `GCodeWriter.cpp:680`) — the raised-above-nominal bookkeeping
    // belongs to deferred travel consumption.
    state.lifted_amount = state.options.z_hop;
    // `GCodeWriter::eager_lift` zeroes `m_to_lift` (`GCodeWriter.cpp:679`):
    // a hop deferred by an earlier retract is realized by this eager lift,
    // so the following travel sees the nozzle already lifted and emits a
    // pure XY move (`will_move_z` false → `travel_to_xy`).
    state.pending_lift = None;
}

/// The spiral-vase branch of `GCodeWriter::lazy_lift` (`GCodeWriter.cpp:917-924`).
pub(in crate::project_slice::gcode_emit::motion) fn append_spiral_vase(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    append_spiral_vase_inner(output, state, false);
}

/// `GCode::set_extruder`'s `retract(true, false)` lazy lift with
/// `m_spiral_vase != nullptr` (`GCode.cpp:11062`, `GCodeWriter.cpp:917-924`):
/// toolchange sets `needs_lift` even when the retraction length is zero, and
/// the spiral branch lifts immediately rather than deferring in `m_to_lift`.
pub(in crate::project_slice::gcode_emit::motion) fn append_spiral_vase_toolchange(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    append_spiral_vase_inner(output, state, true);
}

fn append_spiral_vase_inner(output: &mut Vec<u8>, state: &mut EmitState, toolchange: bool) {
    // `GCodeWriter::lazy_lift` only lifts when `m_lifted == 0 && m_to_lift == 0`.
    if state.lifted_amount > 0.0 || state.pending_lift.is_some() {
        return;
    }
    // `must_skip_lift_now` (`GCodeWriter.cpp:53-56`): no belt lift from an unclear position.
    if (state.belt.is_some() && !state.positioned)
        || state.options.z_hop <= 0.0
        || (!toolchange
            && !(state.options.retraction_length > 0.0 || state.options.use_firmware_retraction))
        || !is_allowed_at(state, state.writer_z.unwrap_or(state.layer_z))
    {
        return;
    }
    let feedrate = z_feedrate(state);
    let raised = state.writer_z.unwrap_or(state.layer_z) + state.options.z_hop;
    let words = state.z_words(raised);
    let formatted_feedrate = state.feedrate.format(feedrate);
    let comment = if state.options.gcode_comments {
        " ; lift Z"
    } else {
        ""
    };
    output.extend_from_slice(format!("G1 {words} F{formatted_feedrate}{comment}\n").as_bytes());
    state.current_feedrate = feedrate;
    state.record_z(raised);
    state.lifted = true;
    state.lifted_amount = state.options.z_hop;
}

// GCodeWriter::_travel_to_z also emits the remapped fallback for a spiral.
pub(in crate::project_slice::gcode_emit::motion) fn append_linear(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    raised_z: f64,
    comment: &str,
) {
    let feedrate = z_feedrate_at(state, raised_z);
    let comment = if state.options.gcode_comments {
        comment
    } else {
        ""
    };
    output.extend_from_slice(
        format!(
            "G1 {} F{}{comment}\n",
            state.z_words(raised_z),
            state.feedrate.format(feedrate)
        )
        .as_bytes(),
    );
    state.current_feedrate = feedrate;
}
