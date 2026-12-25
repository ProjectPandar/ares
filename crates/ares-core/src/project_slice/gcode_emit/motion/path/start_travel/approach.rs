//! First-travel approach emission — the `needs_travel` branch of
//! `start_travel::emit` (`GCode.cpp:6378-7501`, `GCodeWriter.cpp:685-806`).

mod move_emit;
mod waypoints;

use super::dispatch;
use super::retract;
use super::route::{plan_route, polyline_length_scaled, replan_after_retract};
use crate::project_slice::gcode_emit::motion::{
    EmitState, LayerGeometry, append_object_start, arc, begin_path_travel, exclusion, travel,
};

pub(super) struct Approach<'a> {
    pub(super) first_scaled: (i64, i64),
    pub(super) first_x: f64,
    pub(super) first_y: f64,
    pub(super) feature: &'static str,
    pub(super) is_perimeter: bool,
    pub(super) comment: &'a str,
    pub(super) geometry: LayerGeometry<'a>,
    pub(super) first_position: bool,
    pub(super) layer_change_travel: bool,
    pub(super) slope_start_z: Option<f64>,
    pub(super) target_z: f64,
    pub(super) explicit_z: Option<f64>,
    pub(super) type2_entry: bool,
}

/// Returns `(travel_set_layer_z, restate_if_undefined,
/// consumed_change_layer_flag)`.
pub(super) fn emit_needs_travel(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    approach: Approach<'_>,
) -> Result<(bool, bool, bool), crate::SliceError> {
    let Approach {
        first_scaled,
        first_x,
        first_y,
        feature,
        is_perimeter,
        comment,
        geometry,
        first_position,
        layer_change_travel,
        slope_start_z,
        target_z,
        explicit_z,
        type2_entry,
    } = approach;
    let mut first_scaled = first_scaled;
    let original_first_scaled = first_scaled;
    // Upstream's `travel` polyline anchors at `m_last_pos` — the last
    // EXTRUDED point (`GCode.cpp:7356`), not the head position left by a
    // clipped loop-tail / wipe move. `local_cursor` returns exactly that
    // scaled-int anchor (`motion::local_cursor`), so the retraction length
    // and internal-region checks measure from the pre-clip position.
    let cursor = crate::project_slice::gcode_emit::motion::local_cursor(state, geometry);
    // `GCode.cpp:10437-10447`: the straight travel starts at the pending
    // start position while exclusion volumes leave the last one undefined.
    let travel_start = if state.exclusion_volumes.is_some() {
        exclusion::travel_start_local(state, cursor)
    } else {
        cursor
    };
    let travel_length = ((first_scaled.0 - travel_start.x()) as f64)
        .hypot((first_scaled.1 - travel_start.y()) as f64);
    begin_path_travel(output, state, feature, travel_length);
    // `GCode.cpp:6378`: the path's first travel carries
    // "move to first {description} point" under `gcode_comments`.
    let first_travel_comment = comment;
    let mut destination = crate::geometry::Point::new(first_scaled.0, first_scaled.1);
    let original_destination = destination;
    // Orca decides the travel retraction on the routed polyline
    // (`GCode.cpp:7424-7425` re-checks `needs_retraction` after
    // `avoid_crossing_perimeters.travel_to`), so route first and then
    // decide; a wiping retract moves the head and the route is planned
    // again from the new position (`GCode.cpp:7436-7443`).
    // `GCode.cpp:7350` captures `used_external_mp_once` at travel_to
    // entry, before the first planning slot consumes it.
    let used_external_mp_once = state.use_external_mp_once;
    let mut exclusion_rerouted = false;
    let mut exclusion_local: Option<Vec<crate::geometry::Point>> = None;
    let mut route = plan_route(state, &geometry, first_x, first_y)?;
    if state.exclusion_volumes.is_some() {
        let path = waypoints::local_route_path(state, &geometry, cursor, destination, &route);
        if let Some(local) = exclusion::route_travel(state, &path, target_z, false) {
            waypoints::apply_exclusion_route(
                state,
                &geometry,
                waypoints::ExclusionRouteTarget {
                    route: &mut route,
                    local_path: &local,
                    destination: &mut destination,
                    first_scaled: &mut first_scaled,
                },
            );
            exclusion_local = Some(local);
            exclusion_rerouted = true;
        }
    }
    // `reset_once_modifiers` (`GCode.cpp:7429-7431`) clears both
    // once-modifiers immediately after the first planning slot, before
    // the retraction branch — the post-wipe re-plan (`:7444-7452`)
    // therefore routes with the disable already cleared.
    state.avoid_crossing_disabled_once = false;
    state.use_external_mp_once = false;
    // `GCode.cpp:7528-7533`: the routed length gate runs in coord_t —
    // upstream `Polyline::length()` sums scaled hypots and compares
    // against `scale_(retraction_minimum_travel)`. Every consumer of
    // `skip_retraction` below is gated on `route_reaches_minimum`, so
    // short stepover travels skip all Clipper containment checks.
    let scaled_min = geometry
        .scale
        .scaled_delta(state.options.retraction_minimum_travel);
    let routed_length =
        polyline_length_scaled(cursor, destination, &route, geometry.scale, state.offset);
    let route_reaches_minimum = routed_length >= scaled_min;
    let skip_retraction = route_reaches_minimum
        && super::super::retraction::should_skip_retraction(
            state,
            geometry,
            (feature, is_perimeter),
            [cursor, destination],
            &route,
        );
    let lift_mode = if state.options.z_hop_type == crate::ZHopType::Auto
        && route_reaches_minimum
        && !skip_retraction
        && state.auto_lift.crosses_overhang(
            state,
            [
                cursor,
                if route.len() == 1 {
                    destination
                } else {
                    // Detour coordinates originate as integers; recover them
                    // before clipping rather than truncating the added origin.
                    crate::geometry::Point::new(
                        ((route[0].x - state.offset.0) / geometry.scale.factor()).round() as i64,
                        ((route[0].y - state.offset.1) / geometry.scale.factor()).round() as i64,
                    )
                },
            ],
            geometry.scale,
        ) {
        crate::project_slice::gcode_emit::motion::LiftMode::Spiral
    } else {
        travel::lift_mode_for(state, false)
    };
    let had_pending_lift = state.pending_lift.is_some();
    // Upstream calls `retract()` on every qualifying travel
    // (`needs_retraction` has no retracted check, `GCode.cpp:7528-7647`);
    // `Extruder::retract` emits `max(0, length - m_retracted)`
    // (`Extruder.cpp:75-84`) — a template-assigned PARTIAL retract tops
    // up rather than skipping.
    let retract = state.extruder.retracted_amount < travel::effective_retraction_length(state)
        && route_reaches_minimum
        && !skip_retraction;
    let cursor_before_retract = cursor;
    let last_pos_before_retract = state.last_scaled_position;
    {
        let geometry_ref = geometry;
        retract::decide(
            output,
            state,
            retract::RetractContext {
                retract,
                route_reaches_minimum,
                skip_retraction,
                destination_feature: feature,
            },
            &mut |state| {
                // `GCode.cpp:10607–10614`, OrcaSlicer 2.5.0: restore the
                // external one-shot only for the second perimeter call.
                let restore_external = state.options.reduce_crossing_wall && used_external_mp_once;
                if restore_external {
                    state.use_external_mp_once = true;
                }
                let replanned = replan_after_retract(state, &geometry_ref, first_x, first_y);
                if restore_external {
                    state.avoid_crossing_disabled_once = false;
                    state.use_external_mp_once = false;
                }
                route = replanned?;
                Ok(())
            },
        )?;
    }
    let retracted_moved = state.last_scaled_position != last_pos_before_retract;
    if retracted_moved {
        destination = original_destination;
        first_scaled = original_first_scaled;
        exclusion_local = None;
        exclusion_rerouted = false;
    }
    if route_reaches_minimum && !skip_retraction {
        let current_cursor =
            crate::project_slice::gcode_emit::motion::local_cursor(state, geometry);
        let path =
            waypoints::local_route_path(state, &geometry, current_cursor, destination, &route);
        let second_rerouted =
            if let Some(local) = exclusion::route_travel(state, &path, target_z, true) {
                waypoints::apply_exclusion_route(
                    state,
                    &geometry,
                    waypoints::ExclusionRouteTarget {
                        route: &mut route,
                        local_path: &local,
                        destination: &mut destination,
                        first_scaled: &mut first_scaled,
                    },
                );
                exclusion_local = Some(local);
                true
            } else {
                false
            };
        exclusion_rerouted = second_rerouted
            || (!retracted_moved && current_cursor == cursor_before_retract && exclusion_rerouted);
    }
    if !had_pending_lift && state.pending_lift.is_some() {
        state.pending_lift = Some(lift_mode);
    }
    let explicit_zs = waypoints::explicit_route_z(
        if exclusion_rerouted {
            exclusion_local.as_deref()
        } else {
            None
        },
        explicit_z,
        state.writer_z.unwrap_or(state.layer_z),
    );
    let first_travel = route[0];
    let (travel_x, travel_y) = (first_travel.x, first_travel.y);
    append_object_start(output, state);
    // Upstream never schedules a layer-start lift without a retraction
    // (`GCode.cpp:5692-5698`: `change_layer`'s own retract — gated on
    // `retract_when_changing_layer` — is the only deferral source; with
    // it off, `m_to_lift` stays 0 and `travel_to_xyz` leaves the
    // destination at the layer z, `GCodeWriter.cpp:701-710`).
    // `GCodeWriter::travel_to_xyz` (`GCodeWriter.cpp:685-707`) only raises
    // the travel destination for a hop scheduled with this travel
    // (`m_to_lift`); a nozzle already lifted by an earlier sequence (the
    // layer-end timelapse retract, a deferred layer-change lift) travels
    // flat in XY and the unlift descends at the destination.
    // The consumption gate is stricter than lazy_lift's positive scheduling
    // gate (`GCodeWriter.cpp:637,700`; `libslic3r.h:52`).
    let lifted_for_travel =
        state.pending_lift.is_some() && state.options.z_hop.abs() > travel::EPSILON;
    let mut pending_target: Option<f64> = None;
    // The print's first travel has no known source position, so Orca
    // cannot slope/spiral from it (`GCodeWriter.cpp:travel_to_xyz`
    // skips those branches when `is_current_position_clear()` is
    // false). A pending normal lift still raises before the XY move
    // (`NormalLift` `slop_move`), and both paths end with the separate
    // `_travel_to_z` re-statement from the unclear-position branch.
    // A detour first leg targets nominal Z, before any explicit terminal Z.
    let leg_z = if let Some(zs) = explicit_zs.as_ref() {
        zs[0]
    } else if state.belt.is_some() && state.spiral_vase {
        slope_start_z.unwrap_or(target_z)
    } else if route.len() > 1 && !type2_entry {
        state.layer_z
    } else {
        slope_start_z.unwrap_or(target_z)
    };
    let first_travel_lift = if first_position {
        // Upstream: a first-travel lift exists via the travel's own
        // retraction (`GCode.cpp:7440` needs_retraction →
        // `GCodeWriter.cpp:626-648` maybe_zlift defers `m_to_lift`).
        // With the nozzle ALREADY retracted (the start gcode's
        // retract, e.g. Kobra), `retract()` still runs — dE is a
        // no-op but maybe_zlift defers. And with an UNCLEAR source
        // position upstream's travel polyline starts at (0,0), so
        // Upstream still applies the `retraction_minimum_travel` length
        // gate (`GCode.cpp:7530-7533`) — the (0,0)-origin travel can be
        // below it, in which case no retraction and no deferred hop run.
        // `needs_lift` (`GCode.cpp:7678-7681`): zero retraction length
        // (no firmware retraction) never schedules a deferred hop.
        if !skip_retraction
            && route_reaches_minimum
            && state.pending_lift.is_none()
            && state.options.z_hop > 0.0
            && (state.options.retraction_length > 0.0 || state.options.use_firmware_retraction)
            && !state.spiral_vase
            // `lazy_lift` gates on the LIVE writer Z (`GCodeWriter.cpp:
            // 633-639`) — a template `position[2]` assignment moves the
            // eligibility origin off the nominal layer z.
            && travel::lift_is_allowed_at(
                state,
                state.writer_z.unwrap_or(state.layer_z),
            )
            && state.lifted_amount <= 0.0
        {
            state.pending_lift = Some(lift_mode);
        }
        state
            .pending_lift
            .take_if(|_| state.options.z_hop.abs() > travel::EPSILON)
    } else {
        pending_target = travel::emit_pending_lift(
            output,
            arc::Point {
                x: travel_x,
                y: travel_y,
            },
            // The upstream lift target compares against the travel's
            // destination z for THIS leg (`GCodeWriter.cpp:701-709`):
            // `travel_to_xyz` lifts to the NOMINAL z on the first
            // detour waypoint and applies the scarf z only on the
            // route's final leg (`GCode.cpp:7488-7498`).
            leg_z,
            state,
            first_travel_comment,
        );
        None
    };
    let move_outcome = move_emit::emit_approach_move(
        output,
        state,
        move_emit::MoveContext {
            travel_x,
            travel_y,
            first_travel_comment,
            first_position,
            layer_change_travel,
            lifted_for_travel,
            pending_target,
            first_travel_lift,
            slope_start_z: explicit_zs.as_ref().map_or(slope_start_z, |zs| Some(zs[0])),
            leg_z,
            type2_entry,
        },
    );
    state.x = travel_x;
    state.y = travel_y;
    let detour_set_layer_z = if let Some(zs) = explicit_zs.as_ref() {
        waypoints::emit_explicit_waypoints(output, state, &route, zs, first_travel_comment)
    } else {
        waypoints::emit_detour_waypoints(output, state, &route, slope_start_z, first_travel_comment)
    };
    let travel_set_layer_z = move_outcome.travel_set_layer_z || detour_set_layer_z;
    state.last_scaled_position = first_scaled;
    state.last_position_defined = true;
    state.pending_start_position = None;
    state.positioned = true;
    state.current_feedrate = state.travel_feedrate;

    // The forced writer move emits even after combined XYZ reaches nominal Z
    // (`GCodeWriter.cpp:1156–1199`).
    let restate_if_undefined = move_outcome.combined_nominal_xyz
        || (move_outcome.restate_if_undefined && !travel_set_layer_z);
    // `GCode.cpp:10650-10679` clears `m_need_change_layer_lift_z` on the
    // first `travel_to_xyz` leg whenever the routed travel reaches that
    // call. The upstream polyline is built with the two-point constructor
    // `Polyline(travel_start, point)` (`GCode.cpp:10449`,
    // `Polyline.hpp:33-38`), which stores both points unconditionally, so
    // the routed travel always has at least two points here and the flag
    // is consumed. (Only an avoidance reroute that shrinks the polyline
    // below two points could leave it live upstream; the routed result
    // here starts at the cursor and ends at the destination, and a
    // single-point route is the coincident case the constructor still
    // counts as two upstream.)
    let consumed_change_layer_flag = true;
    Ok((
        travel_set_layer_z,
        restate_if_undefined,
        consumed_change_layer_flag,
    ))
}

/// `GCodeWriter::will_move_z` (`GCodeWriter.cpp:916-928`): a lifted
/// nozzle treats a target z inside `[pos - m_lifted, pos]` as a no-op;
/// only without a positive lift does the bare `abs(delta) < EPSILON`
/// shortcut apply.
pub(in crate::project_slice::gcode_emit) fn travel_will_move_z(state: &EmitState, z: f64) -> bool {
    let pos = state.writer_z.unwrap_or(state.layer_z);
    if state.lifted_amount > 0.0 {
        let nominal = pos - state.lifted_amount;
        if z >= nominal && z <= pos {
            return false;
        }
    } else if (pos - z).abs() < travel::EPSILON {
        return false;
    }
    true
}
