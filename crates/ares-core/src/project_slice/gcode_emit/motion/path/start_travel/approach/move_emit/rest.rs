//! Post-descent first-travel branches (`GCodeWriter.cpp:725-806`).

use super::super::super::super::travel_emit;
use super::super::dispatch;
use super::super::waypoints::final_travel_feedrate;
use super::tail;
use crate::project_slice::gcode_emit::motion::format::Precision;
use crate::project_slice::gcode_emit::motion::{EmitState, PendingLift, travel};

pub(super) struct Rest<'a> {
    pub(super) travel_x: f64,
    pub(super) travel_y: f64,
    pub(super) first_travel_comment: &'a str,
    pub(super) first_position: bool,
    pub(super) layer_change_travel: bool,
    pub(super) pending_target: Option<f64>,
    pub(super) first_travel_lift: Option<PendingLift>,
    pub(super) slope_start_z: Option<f64>,
    pub(super) leg_z: f64,
    pub(super) cancelled_lift: bool,
    pub(super) live_feedrate: f64,
    pub(super) descend_after_xy: bool,
    pub(super) z_travel_precision: Precision,
    pub(super) xy_travel_precision: Precision,
}

pub(super) struct FirstPosition<'a> {
    pub(super) travel_x: f64,
    pub(super) travel_y: f64,
    pub(super) comment: &'a str,
    pub(super) lift: Option<PendingLift>,
    pub(super) leg_z: f64,
}

pub(super) fn emit_rest(output: &mut Vec<u8>, state: &mut EmitState, rest: Rest<'_>) -> bool {
    let Rest {
        travel_x,
        travel_y,
        first_travel_comment,
        first_position,
        layer_change_travel,
        pending_target,
        first_travel_lift,
        slope_start_z,
        leg_z,
        cancelled_lift,
        live_feedrate,
        descend_after_xy,
        z_travel_precision,
        xy_travel_precision,
    } = rest;
    if layer_change_travel && state.extruder.retracted && !descend_after_xy {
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
        return true;
    }
    if descend_after_xy {
        let feedrate = final_travel_feedrate(state, [travel_x, travel_y, leg_z]);
        travel_emit::descend_after_xy(
            output,
            state,
            (travel_x, travel_y, leg_z),
            feedrate,
            first_travel_comment,
        );
        return true;
    }
    if cancelled_lift && (state.positioned || state.belt.is_some()) {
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
        return !first_position;
    }
    if first_position {
        let lift = first_travel_lift.or_else(|| {
            state
                .pending_lift
                .take_if(|l| l.amount.abs() > travel::EPSILON)
        });
        if let Some(set) = lift.and_then(|lift| {
            emit_first_position(
                output,
                state,
                FirstPosition {
                    travel_x,
                    travel_y,
                    comment: first_travel_comment,
                    lift: Some(lift),
                    leg_z,
                },
            )
        }) {
            return set;
        }
    }
    tail::emit_tail(
        output,
        state,
        tail::Tail {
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
        },
    )
}

fn emit_first_position(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    first: FirstPosition<'_>,
) -> Option<bool> {
    // `GCodeWriter.cpp:700-710`: only a deferred hop above EPSILON is
    // consumed, independently of the retracted flag. A subthreshold
    // pending lift takes the ordinary travel branch and remains set.
    let lift = first.lift?;
    dispatch::emit_retracted_first_travel(
        output,
        state,
        dispatch::FirstTravel {
            travel_x: first.travel_x,
            travel_y: first.travel_y,
            comment: first.comment,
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
            dest_z: first.leg_z,
        },
    );
    Some(false)
}
