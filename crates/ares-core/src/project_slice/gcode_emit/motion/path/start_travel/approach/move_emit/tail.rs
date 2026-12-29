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

#[allow(clippy::too_many_lines)]
pub(super) fn emit_tail(output: &mut Vec<u8>, state: &mut EmitState, ctx: Tail<'_>) -> bool {
    let Tail {
        travel_x,
        travel_y,
        first_travel_comment,
        first_position,
        layer_change_travel,
        pending_target,
        slope_start_z,
        leg_z,
        cancelled_lift,
        live_feedrate,
        z_travel_precision,
        xy_travel_precision,
    } = ctx;
    let mut travel_set_layer_z = false;
    if layer_change_travel {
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
                (travel_x, travel_y),
                state.travel_feedrate,
                (first_travel_comment, z_travel_precision.clone()),
            );
            let z_feedrate = travel::lift_z_feedrate(state);
            output.extend_from_slice(
                format!(
                    "G1 Z{} F{}\n",
                    z_travel_precision.axis(leg_z),
                    state.feedrate.format(z_feedrate)
                )
                .as_bytes(),
            );
            state.current_feedrate = z_feedrate;
            state.record_z(leg_z);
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
                    x: travel_x,
                    y: travel_y,
                    z: leg_z,
                },
                feedrate,
                first_travel_comment,
            );
        }
        travel_set_layer_z = true;
    } else if let Some(z) = pending_target {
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
                x: travel_x,
                y: travel_y,
                z,
            },
            state.travel_feedrate,
            first_travel_comment,
        );
        state.record_z(z);
        travel_set_layer_z = z == leg_z;
    } else if slope_start_z.is_some() {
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
        if (leg_z - live_z).abs() < travel::EPSILON {
            travel_emit::xy_with_comment(
                output,
                state,
                (travel_x, travel_y),
                live_feedrate,
                ("", xy_travel_precision),
            );
        } else if !state.positioned {
            // Unclear position: upstream's `travel_to_xyz` splits into
            // XY (with the travel comment) then a separate `_travel_to_z`
            // re-statement (`GCodeWriter.cpp:792-798, 753-764`).
            travel_emit::xy_with_comment(
                output,
                state,
                (travel_x, travel_y),
                final_travel_feedrate(state, [travel_x, travel_y, leg_z]),
                (first_travel_comment, z_travel_precision.clone()),
            );
            let z_feedrate = travel::lift_z_feedrate(state);
            output.extend_from_slice(
                format!(
                    "G1 Z{} F{}{first_travel_comment}\n",
                    z_travel_precision.axis(leg_z),
                    state.feedrate.format(z_feedrate)
                )
                .as_bytes(),
            );
            state.current_feedrate = z_feedrate;
            state.record_z(leg_z);
        } else {
            travel_emit::xyz_with_comment(
                output,
                state,
                crate::Point3d {
                    x: travel_x,
                    y: travel_y,
                    z: leg_z,
                },
                final_travel_feedrate(state, [travel_x, travel_y, leg_z]),
                first_travel_comment,
            );
        }
        travel_set_layer_z = true;
    } else if travel_will_move_z(state, leg_z) && state.positioned {
        // GCodeWriter.cpp:1096-1105,1115-1139: known position with no lift
        // and a Z change performs the actual XYZ move and cancels the lift.
        travel_emit::xyz_with_comment(
            output,
            state,
            crate::Point3d {
                x: travel_x,
                y: travel_y,
                z: leg_z,
            },
            final_travel_feedrate(state, [travel_x, travel_y, leg_z]),
            first_travel_comment,
        );
        travel_set_layer_z = true;
    } else {
        // Same-Z returns before the unclear-position split. Cancelling a lift
        // already selected the actual-Z branch (`GCodeWriter.cpp:1096–1139`).
        let split_position = first_position
            && (cancelled_lift
                || state.writer_z.is_none()
                || state.layer_change_travel_pending
                || travel_will_move_z(state, leg_z));
        let xy_feedrate = if split_position && state.belt.is_none() {
            state.options.travel_feedrate
        } else if split_position {
            state.travel_feedrate
        } else {
            live_feedrate
        };
        // The no-Z-change `travel_to_xy(to_2d(point))` branch drops the
        // comment for ordinary same-Z XY travels (`GCodeWriter.cpp:780`);
        // the unclear-position split (first travel) DOES emit it on both
        // legs (`GCodeWriter.cpp:754-763`).
        travel_emit::xy_with_comment(
            output,
            state,
            (travel_x, travel_y),
            xy_feedrate,
            if split_position {
                (first_travel_comment, z_travel_precision.clone())
            } else {
                ("", xy_travel_precision)
            },
        );
        if split_position && state.belt.is_none() {
            let z_feedrate = travel::lift_z_feedrate(state);
            output.extend_from_slice(
                format!(
                    "G1 Z{} F{}{first_travel_comment}\n",
                    z_travel_precision.axis(leg_z),
                    state.feedrate.format(z_feedrate)
                )
                .as_bytes(),
            );
            state.current_feedrate = z_feedrate;
            state.record_z(leg_z);
        }
    }
    travel_set_layer_z
}
