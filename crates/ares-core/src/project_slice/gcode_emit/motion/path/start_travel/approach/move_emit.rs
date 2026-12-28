//! The first-travel approach branch chain (`GCodeWriter.cpp:685-806`):
//! spiral-vase, template-lifted, lifted, layer-change and same-layer
//! travel shapes.

use super::super::super::{retraction, travel_emit};
use super::dispatch;
use super::travel_will_move_z;
use super::waypoints::final_travel_feedrate;
use crate::project_slice::gcode_emit::motion::{EmitState, PendingLift, travel};

pub(super) struct MoveContext<'a> {
    pub travel_x: f64,
    pub travel_y: f64,
    pub first_travel_comment: &'a str,
    pub first_position: bool,
    pub layer_change_travel: bool,
    /// A pending lift strictly above EPSILON, captured before consumption.
    /// This is the deferred hop that applies to THIS travel.
    pub lifted_for_travel: bool,
    /// `emit_pending`'s raised destination (when a pending lift ran).
    pub pending_target: Option<f64>,
    pub first_travel_lift: Option<PendingLift>,
    pub slope_start_z: Option<f64>,
    pub leg_z: f64,
}

#[allow(clippy::too_many_lines)]
pub(super) fn emit_approach_move(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    ctx: MoveContext<'_>,
) {
    let MoveContext {
        travel_x,
        travel_y,
        first_travel_comment,
        first_position,
        layer_change_travel,
        lifted_for_travel,
        pending_target,
        first_travel_lift,
        slope_start_z,
        leg_z,
    } = ctx;
    let z_travel_precision = state.configured_precision();
    let xy_travel_precision = state.precision();
    let live_feedrate = state.pointwise_travel_feedrate([
        travel_x,
        travel_y,
        state.writer_z.unwrap_or(state.layer_z),
    ]);
    let mut travel_set_layer_z = false;
    // The actual-Z branch cancels an existing lift when the destination
    // falls outside the lifted band. A just-consumed pending lift instead
    // travels at the raised Z and keeps the lift for a separate descent
    // (`GCodeWriter.cpp:1000–1093`, Artillery M1 Pro).
    // `will_move_z` true while lifted: upstream cancels the lift and
    // emits the combined `G1 X Y Z{dest}` (`GCodeWriter.cpp:782-806`)
    // — including the floating-point edge where `pos - m_lifted`
    // lands one ulp above the nominal z (0.6 - 0.4 > 0.2), which
    // legitimately merges a lift+descend pair that an epsilon-based
    // check would leave split.
    // `travel_to_xyz` bypasses the lifted dead-band when force_z is set
    // (GCodeWriter.cpp:771). This flag also applies to an unclear position
    // after timelapse; the approach-shape flag excludes that case.
    let cancelled_lift = pending_target.is_none()
        && state.lifted_amount > 0.0
        && (state.layer_change_travel_pending || travel_will_move_z(state, leg_z));
    let live_z = state.writer_z.unwrap_or(state.layer_z);
    let xy_delta = ((travel_x - state.x).powi(2) + (travel_y - state.y).powi(2)).sqrt();
    // `GCodeWriter::travel_to_xyz` (`GCodeWriter.cpp:1112-1139 (v2.5.5)`):
    // a lifted nozzle that must end lower travels at the lifted height and
    // descends only at the target, so it never sinks across the print.
    let descend_after_xy = state.lifted_amount > travel::EPSILON
        && leg_z < live_z - travel::EPSILON
        && state.positioned
        && xy_delta > travel::EPSILON;
    let rebase_lift = !lifted_for_travel
        && !cancelled_lift
        && pending_target.is_none()
        && state.lifted_amount > 0.0;
    if cancelled_lift {
        state.lifted = false;
        state.lifted_amount = 0.0;
    }
    if state.spiral_vase
        && state.lifted_amount > 0.0
        && !first_position
        && (layer_change_travel
            || (state.layer_z + state.options.z_hop) - state.options.z_hop > state.layer_z)
    {
        travel_emit::xyz_with_comment(
            output,
            state,
            crate::Point3d {
                x: travel_x,
                y: travel_y,
                z: state.layer_z,
            },
            live_feedrate,
            first_travel_comment,
        );
        travel_set_layer_z = true;
    } else if state.template_lifted
        && !lifted_for_travel
        && state.lifted_amount > 0.0
        && !first_position
        && !travel_will_move_z(state, leg_z)
    {
        // Pure XY while still lifted: upstream's no-Z-change branch calls
        // `travel_to_xy(to_2d(point))` WITHOUT the comment
        // (`GCodeWriter.cpp:771-780`). A hop scheduled for this travel
        // takes the `lifted_amount` XYZ branch below instead; the older
        // template lift must not swallow it and leave a stale amount to
        // subtract from the restored layer Z.
        travel_emit::xy_with_comment(
            output,
            state,
            (travel_x, travel_y),
            live_feedrate,
            ("", xy_travel_precision),
        );
        state.template_lifted = false;
    } else if state.lifted_amount > 0.0 && (lifted_for_travel || !travel_will_move_z(state, leg_z))
    {
        if !lifted_for_travel {
            travel_emit::xy_with_comment(
                output,
                state,
                (travel_x, travel_y),
                live_feedrate,
                ("", xy_travel_precision),
            );
        } else {
            // The lifted nozzle travels at the raised destination —
            // when the pending-lift preliminary move didn't fit (short
            // slope), upstream still targets `dest_point(2) = m_to_lift
            // + m_pos(2)` (`GCodeWriter.cpp:705-710`), which
            // `emit_pending` computed but did not emit as a Z move.
            let raised = pending_target.unwrap_or_else(|| state.writer_z.unwrap_or(state.layer_z));
            travel_emit::xyz_with_comment(
                output,
                state,
                crate::Point3d {
                    x: travel_x,
                    y: travel_y,
                    z: raised,
                },
                state.travel_feedrate,
                first_travel_comment,
            );
        }
    } else if layer_change_travel && state.extruder.retracted && !descend_after_xy {
        // With a hop actually deferred, the earlier `state.lifted_amount > 0.0`
        // branch emitted the ramp and the combined layer+hop travel;
        // with no hop in play (the enforce gate blocked the
        // change-layer hop), `m_need_change_layer_lift_z`
        // (`GCode.cpp:7479-7482`) forces the plain combined xyz move.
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
    } else if descend_after_xy {
        let feedrate = final_travel_feedrate(state, [travel_x, travel_y, leg_z]);
        travel_emit::xy_with_comment(
            output,
            state,
            (travel_x, travel_y),
            feedrate,
            (first_travel_comment, z_travel_precision.clone()),
        );
        state.x = travel_x;
        state.y = travel_y;
        let z_feedrate = travel::lift_z_feedrate_at(state, leg_z);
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
        state.template_lifted = false;
        travel_set_layer_z = true;
    } else if cancelled_lift && (state.positioned || state.belt.is_some()) {
        // GCodeWriter.cpp:997,1115–1139 uses regular travel speed here
        // unless a pointwise first-layer test is active for a belt.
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
        travel_set_layer_z = !first_position;
    } else if first_position
        && let Some(lift) = first_travel_lift.or_else(|| {
            state
                .pending_lift
                .take_if(|l| l.amount.abs() > travel::EPSILON)
        })
    {
        // `GCodeWriter.cpp:700-710`: only a deferred hop above EPSILON is
        // consumed, independently of the retracted flag. A subthreshold
        // pending lift takes the ordinary travel branch and remains set.
        dispatch::emit_retracted_first_travel(
            output,
            state,
            dispatch::FirstTravel {
                travel_x,
                travel_y,
                comment: first_travel_comment,
                lift,
                // `is_current_position_clear` decides the XY+Z-restate vs
                // combined-XYZ shape (`GCodeWriter.cpp:748-777`) — a
                // machine-start `position` write-back seeds the cursor
                // (`m_last_pos`) but leaves the position unclear
                // (`GCode.cpp:3139-3140`), so track `state.positioned`, not
                // `never_positioned`.
                never_positioned: !state.positioned,
                // The upstream lift compares against this leg's travel
                // destination: the NOMINAL layer z on a detour first leg,
                // the scarf slope start on the direct leg
                // (`GCode.cpp:7481-7498`).
                dest_z: leg_z,
            },
        );
    } else if layer_change_travel {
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
    if rebase_lift && !travel_set_layer_z {
        // `travel_to_xyz` rebases its lift on the XY-only branch
        // (GCodeWriter.cpp:1096–1105). Preserve the subtraction order.
        let nominal_z = state.writer_z.unwrap_or(state.layer_z) - state.lifted_amount;
        state.lifted_amount -= leg_z - nominal_z;
        if state.lifted_amount.abs() < travel::EPSILON {
            state.lifted_amount = 0.0;
            state.lifted = false;
        }
    }
}
