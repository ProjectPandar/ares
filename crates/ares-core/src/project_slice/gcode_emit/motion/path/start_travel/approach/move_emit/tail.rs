//! Fallback first-travel shapes (`GCodeWriter.cpp:725-806`): layer-change,
//! clamped pending lift, slope/contour, actual Z, and same-Z/unclear splits.

use super::super::super::super::{retraction, travel_emit};
use super::super::travel_will_move_z;
use super::super::waypoints::final_travel_feedrate;
use crate::project_slice::gcode_emit::motion::format::Precision;
use crate::project_slice::gcode_emit::motion::{EmitState, travel};

pub(super) struct Tail<'a> {
    pub travel_x: f64,
    pub travel_y: f64,
    pub first_travel_comment: &'a str,
    pub first_position: bool,
    pub layer_change_travel: bool,
    pub pending_target: Option<f64>,
    pub slope_start_z: Option<f64>,
    pub leg_z: f64,
    pub cancelled_lift: bool,
    pub live_feedrate: f64,
    pub z_travel_precision: Precision,
    pub xy_travel_precision: Precision,
}

pub(super) fn emit_tail(output: &mut Vec<u8>, state: &mut EmitState, ctx: Tail<'_>) -> bool {
    if ctx.layer_change_travel {
        return emit_layer_change(output, state, &ctx);
    }
    if let Some(z) = ctx.pending_target {
        return emit_pending(output, state, &ctx, z);
    }
    if ctx.slope_start_z.is_some() {
        return emit_slope(output, state, &ctx);
    }
    if travel_will_move_z(state, ctx.leg_z) && (state.positioned || state.belt.is_some()) {
        // `GCodeWriter.cpp:1121-1126`: with an axis remap and no
        // `descend_after_xy`, the target is emitted as one remapped XYZ
        // move even when the source position is unclear; only non-remapped
        // writers split XY and Z for an unclear position.
        return emit_actual_z(output, state, &ctx);
    }
    emit_same_z(output, state, &ctx)
}

fn emit_z_after_xy(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    leg_z: f64,
    precision: &Precision,
    comment: &str,
) {
    let z_feedrate = travel::lift_z_feedrate(state);
    output.extend_from_slice(
        format!(
            "G1 Z{} F{}{comment}\n",
            precision.axis(leg_z),
            state.feedrate.format(z_feedrate)
        )
        .as_bytes(),
    );
    state.current_feedrate = z_feedrate;
    state.record_z(leg_z);
}

fn emit_layer_change(output: &mut Vec<u8>, state: &mut EmitState, ctx: &Tail<'_>) -> bool {
    // The sloped split only applies when a lift actually exists
    // (`GCodeWriter.cpp:725-757`: slope/spiral moves come from the
    // `m_to_lift` block; with no lift the plain combined XYZ path
    // emits the destination directly).
    let has_lift = state.lifted_amount > 0.0
        || state
            .pending_lift
            .is_some_and(|lift| lift.amount.abs() > travel::EPSILON);
    if has_lift
        && state.options.z_hop > 0.0
        && retraction::uses_sloped_lift(state.options.z_hop_type)
    {
        travel_emit::xy_with_comment(
            output,
            state,
            (ctx.travel_x, ctx.travel_y),
            state.travel_feedrate,
            (ctx.first_travel_comment, ctx.z_travel_precision.clone()),
        );
        emit_z_after_xy(output, state, ctx.leg_z, &ctx.z_travel_precision, "");
    } else {
        // `travel_to_xyz` final branch: pointwise target speed on a belt, raw otherwise (`GCodeWriter.cpp:992-1000,1115-1129`).
        let feedrate = if state.belt.is_some() {
            state.travel_feedrate
        } else {
            state.options.travel_feedrate
        };
        travel_emit::xyz_with_comment(
            output,
            state,
            crate::Point3d {
                x: ctx.travel_x,
                y: ctx.travel_y,
                z: ctx.leg_z,
            },
            feedrate,
            ctx.first_travel_comment,
        );
    }
    true
}

fn emit_pending(output: &mut Vec<u8>, state: &mut EmitState, ctx: &Tail<'_>, z: f64) -> bool {
    // A consumed pending lift whose raised target clamped to the
    // layer z (no hop left) still carries a Z word: upstream's
    // `travel_to_xyz` built `dest_point` from `m_to_lift + m_pos`
    // and emits the combined `G1 X Y Z` even when the result isn't
    // "lifted" (`GCodeWriter.cpp:701-768`). Without this the XY-only
    // fallback would leave the writer at the stale Z.
    travel_emit::xyz_with_comment(
        output,
        state,
        crate::Point3d {
            x: ctx.travel_x,
            y: ctx.travel_y,
            z,
        },
        state.travel_feedrate,
        ctx.first_travel_comment,
    );
    state.record_z(z);
    z == ctx.leg_z
}

fn emit_slope(output: &mut Vec<u8>, state: &mut EmitState, ctx: &Tail<'_>) -> bool {
    // GCode.cpp:6371-6394/7480-7482 supplies contour/sloped or nominal Z;
    // GCodeWriter.cpp:771-806 handles their XY/XYZ travel branches.
    // The first leg's destination z equals the live writer z on a
    // same-z detour (or a clamped approach): upstream's
    // `travel_to_xyz` then takes the XY-only, COMMENTLESS
    // `travel_to_xy(to_2d(point))` branch (`GCodeWriter.cpp:771-780`).
    let live_z = state.writer_z.unwrap_or(state.layer_z);
    // Upstream takes the XY-only branch when `std::abs(delta(2)) <
    // EPSILON` — STRICTLY below 1e-4 (`GCodeWriter.cpp:927`,
    // `libslic3r.h:52`).
    if (ctx.leg_z - live_z).abs() < travel::EPSILON {
        travel_emit::xy_with_comment(
            output,
            state,
            (ctx.travel_x, ctx.travel_y),
            ctx.live_feedrate,
            ("", ctx.xy_travel_precision.clone()),
        );
    } else if !state.positioned && state.belt.is_none() {
        // Unclear position: upstream's `travel_to_xyz` splits into
        // XY (with the travel comment) then a separate `_travel_to_z`
        // re-statement (`GCodeWriter.cpp:792-798, 753-764`). A remapped
        // writer takes the single remapped XYZ branch (`:1121-1126`).
        travel_emit::xy_with_comment(
            output,
            state,
            (ctx.travel_x, ctx.travel_y),
            final_travel_feedrate(state, [ctx.travel_x, ctx.travel_y, ctx.leg_z]),
            (ctx.first_travel_comment, ctx.z_travel_precision.clone()),
        );
        emit_z_after_xy(
            output,
            state,
            ctx.leg_z,
            &ctx.z_travel_precision,
            ctx.first_travel_comment,
        );
    } else {
        travel_emit::xyz_with_comment(
            output,
            state,
            crate::Point3d {
                x: ctx.travel_x,
                y: ctx.travel_y,
                z: ctx.leg_z,
            },
            final_travel_feedrate(state, [ctx.travel_x, ctx.travel_y, ctx.leg_z]),
            ctx.first_travel_comment,
        );
    }
    true
}

fn emit_actual_z(output: &mut Vec<u8>, state: &mut EmitState, ctx: &Tail<'_>) -> bool {
    // GCodeWriter.cpp:1096-1105,1115-1139: known position with no lift
    // and a Z change performs the actual XYZ move and cancels the lift.
    travel_emit::xyz_with_comment(
        output,
        state,
        crate::Point3d {
            x: ctx.travel_x,
            y: ctx.travel_y,
            z: ctx.leg_z,
        },
        final_travel_feedrate(state, [ctx.travel_x, ctx.travel_y, ctx.leg_z]),
        ctx.first_travel_comment,
    );
    true
}

fn emit_same_z(output: &mut Vec<u8>, state: &mut EmitState, ctx: &Tail<'_>) -> bool {
    // Same-Z returns before the unclear-position split. Cancelling a lift
    // already selected the actual-Z branch (`GCodeWriter.cpp:1096–1139`).
    let split_position = ctx.first_position
        && (ctx.cancelled_lift
            || state.writer_z.is_none()
            || state.layer_change_travel_pending
            || travel_will_move_z(state, ctx.leg_z));
    let xy_feedrate = if split_position && state.belt.is_none() {
        state.options.travel_feedrate
    } else if split_position {
        state.travel_feedrate
    } else {
        ctx.live_feedrate
    };
    // The no-Z-change `travel_to_xy(to_2d(point))` branch drops the
    // comment for ordinary same-Z XY travels (`GCodeWriter.cpp:780`);
    // the unclear-position split (first travel) DOES emit it on both
    // legs (`GCodeWriter.cpp:754-763`).
    travel_emit::xy_with_comment(
        output,
        state,
        (ctx.travel_x, ctx.travel_y),
        xy_feedrate,
        if split_position {
            (ctx.first_travel_comment, ctx.z_travel_precision.clone())
        } else {
            ("", ctx.xy_travel_precision.clone())
        },
    );
    if split_position && state.belt.is_none() {
        emit_z_after_xy(
            output,
            state,
            ctx.leg_z,
            &ctx.z_travel_precision,
            ctx.first_travel_comment,
        );
    }
    false
}
