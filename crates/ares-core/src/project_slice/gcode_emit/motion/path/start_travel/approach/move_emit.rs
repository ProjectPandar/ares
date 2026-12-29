//! The first-travel approach branch chain (`GCodeWriter.cpp:685-806`):
//! spiral-vase, template-lifted, lifted, layer-change and same-layer
//! travel shapes.

use super::super::super::travel_emit;
mod rest;
mod tail;
use super::travel_will_move_z;
use crate::project_slice::gcode_emit::motion::format::Precision;
use crate::project_slice::gcode_emit::motion::{EmitState, PendingLift, travel};
use rest::Rest;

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
    pub detour_xy: bool,
}

struct PreDescent<'a> {
    travel_x: f64,
    travel_y: f64,
    first_travel_comment: &'a str,
    first_position: bool,
    layer_change_travel: bool,
    lifted_for_travel: bool,
    pending_target: Option<f64>,
    leg_z: f64,
    detour_xy: bool,
    live_feedrate: f64,
    descend_after_xy: bool,
}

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
        detour_xy,
    } = ctx;
    let z_travel_precision = state.configured_precision();
    let xy_travel_precision = state.precision();
    let live_feedrate = state.pointwise_travel_feedrate([
        travel_x,
        travel_y,
        state.writer_z.unwrap_or(state.layer_z),
    ]);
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
    let cancelled_lift = !detour_xy
        && pending_target.is_none()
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
        && !detour_xy
        && pending_target.is_none()
        && state.lifted_amount > 0.0;
    if cancelled_lift {
        state.lifted = false;
        state.lifted_amount = 0.0;
    }
    let pre = PreDescent {
        travel_x,
        travel_y,
        first_travel_comment,
        first_position,
        layer_change_travel,
        lifted_for_travel,
        pending_target,
        leg_z,
        detour_xy,
        live_feedrate,
        descend_after_xy,
    };
    let travel_set_layer_z =
        if let Some(set) = emit_pre_descent(output, state, &pre, &xy_travel_precision) {
            set
        } else {
            rest::emit_rest(
                output,
                state,
                Rest {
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
                },
            )
        };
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

fn emit_pre_descent(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    pre: &PreDescent<'_>,
    xy_travel_precision: &Precision,
) -> Option<bool> {
    if pre.detour_xy {
        travel_emit::xy_with_comment(
            output,
            state,
            (pre.travel_x, pre.travel_y),
            pre.live_feedrate,
            (pre.first_travel_comment, xy_travel_precision.clone()),
        );
        return Some(false);
    }
    if state.spiral_vase
        && state.lifted_amount > 0.0
        && !pre.first_position
        && !pre.descend_after_xy
        && (pre.layer_change_travel
            || (state.layer_z + state.options.z_hop) - state.options.z_hop > state.layer_z)
    {
        travel_emit::xyz_with_comment(
            output,
            state,
            crate::Point3d {
                x: pre.travel_x,
                y: pre.travel_y,
                z: state.layer_z,
            },
            pre.live_feedrate,
            pre.first_travel_comment,
        );
        return Some(true);
    }
    if state.template_lifted
        && !pre.lifted_for_travel
        && state.lifted_amount > 0.0
        && !pre.first_position
        && !travel_will_move_z(state, pre.leg_z)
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
            (pre.travel_x, pre.travel_y),
            pre.live_feedrate,
            ("", xy_travel_precision.clone()),
        );
        state.template_lifted = false;
        return Some(false);
    }
    if state.lifted_amount > 0.0 && (pre.lifted_for_travel || !travel_will_move_z(state, pre.leg_z))
    {
        if !pre.lifted_for_travel {
            travel_emit::xy_with_comment(
                output,
                state,
                (pre.travel_x, pre.travel_y),
                pre.live_feedrate,
                ("", xy_travel_precision.clone()),
            );
        } else {
            // The lifted nozzle travels at the raised destination —
            // when the pending-lift preliminary move didn't fit (short
            // slope), upstream still targets `dest_point(2) = m_to_lift
            // + m_pos(2)` (`GCodeWriter.cpp:705-710`), which
            // `emit_pending` computed but did not emit as a Z move.
            let raised = pre
                .pending_target
                .unwrap_or_else(|| state.writer_z.unwrap_or(state.layer_z));
            travel_emit::xyz_with_comment(
                output,
                state,
                crate::Point3d {
                    x: pre.travel_x,
                    y: pre.travel_y,
                    z: raised,
                },
                state.travel_feedrate,
                pre.first_travel_comment,
            );
        }
        return Some(false);
    }
    None
}
