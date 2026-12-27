//! The detour-waypoint tail of the first travel (`GCode.cpp:7488-7501`):
//! upstream emits every route waypoint through `travel_to_xy` WITH the F
//! word (the cooling buffer strips unchanged feedrates or zero-length
//! duplicates), and the FINAL waypoint goes through `travel_to_xyz`
//! carrying the scarf destination z when a z ratio applies.

use crate::project_slice::gcode_emit::motion::{EmitState, arc};

pub(super) fn local_route_path(
    state: &EmitState,
    geometry: &crate::project_slice::gcode_emit::motion::LayerGeometry<'_>,
    cursor: crate::geometry::Point,
    destination: crate::geometry::Point,
    route: &[arc::Point],
) -> Vec<crate::geometry::Point> {
    let mut path = Vec::with_capacity(route.len() + 1);
    path.push(cursor);
    let interior = route.len().saturating_sub(1);
    for point in &route[..interior] {
        path.push(crate::geometry::Point::new(
            geometry
                .scale
                .checked_scale_rounded(point.x - state.offset.0)
                .expect("avoid-crossing waypoint stays in coord_t range"),
            geometry
                .scale
                .checked_scale_rounded(point.y - state.offset.1)
                .expect("avoid-crossing waypoint stays in coord_t range"),
        ));
    }
    path.push(destination);
    path
}

/// `GCode.cpp:10470-10485`: replace the route tail with the rerouted local
/// polyline converted back to emitted G-code coordinates.
pub(super) struct ExclusionRouteTarget<'a> {
    pub(super) route: &'a mut Vec<arc::Point>,
    pub(super) local_path: &'a [crate::geometry::Point],
    pub(super) destination: &'a mut crate::geometry::Point,
    pub(super) first_scaled: &'a mut (i64, i64),
}

pub(super) fn apply_exclusion_route(
    state: &EmitState,
    geometry: &crate::project_slice::gcode_emit::motion::LayerGeometry<'_>,
    target: ExclusionRouteTarget<'_>,
) {
    let ExclusionRouteTarget {
        route,
        local_path,
        destination,
        first_scaled,
    } = target;
    route.clear();
    for &local in &local_path[1..] {
        let (x, y) = crate::project_slice::gcode_emit::motion::exclusion::point_to_gcode(
            local,
            state,
            geometry.scale,
        );
        route.push(arc::Point { x, y });
    }
    if let Some(&last) = local_path.last() {
        *destination = last;
        *first_scaled = (last.x(), last.y());
    }
}

/// `GCode.cpp:10630-10686`: interpolate the original explicit travel Z across
/// the routed polyline, using the scaled local path for upstream's length ratio.
pub(super) fn explicit_route_z(
    local_path: Option<&[crate::geometry::Point]>,
    explicit_z: Option<f64>,
    start_z: f64,
) -> Option<Vec<f64>> {
    let local_path = local_path?;
    let target_z = explicit_z?;
    if local_path.len() < 3 {
        return None;
    }
    let mut total = 0.0;
    for pair in local_path.windows(2) {
        let dx = (pair[1].x() - pair[0].x()) as f64;
        let dy = (pair[1].y() - pair[0].y()) as f64;
        total += dx.hypot(dy);
    }
    let total = total.max(1.0);
    let mut traveled = 0.0;
    let mut result = Vec::with_capacity(local_path.len() - 1);
    for pair in local_path.windows(2) {
        let dx = (pair[1].x() - pair[0].x()) as f64;
        let dy = (pair[1].y() - pair[0].y()) as f64;
        traveled += dx.hypot(dy);
        let ratio = (traveled / total).min(1.0);
        result.push(start_z + (target_z - start_z) * ratio);
    }
    Some(result)
}

/// `GCode.cpp:10642-10658`: emit `travel_to_xyz(point, z_i, false)` for each
/// waypoint after the first leg.
pub(super) fn emit_explicit_waypoints(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    route: &[arc::Point],
    zs: &[f64],
    comment: &str,
) {
    state.positioned = true;
    for (offset, point) in route[1..].iter().enumerate() {
        let index = offset + 1;
        emit_travel_to_xyz(output, state, *point, zs[index], comment);
        state.x = point.x;
        state.y = point.y;
    }
}

/// `GCodeWriter::travel_to_xyz` final-branch speed
/// (`GCodeWriter.cpp:995-999,1115-1139`, `GCodeWriter.hpp:223-230`):
/// pointwise first-layer travel speed when a belt point test is installed
/// (`GCode.cpp:3483`), raw `travel_speed` otherwise.
pub(super) fn final_travel_feedrate(state: &EmitState, point: [f64; 3]) -> f64 {
    if state.belt.is_some() {
        state.pointwise_travel_feedrate(point)
    } else {
        state.options.travel_feedrate
    }
}

fn emit_travel_to_xyz(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    point: arc::Point,
    z: f64,
    comment: &str,
) {
    let live_z = state.writer_z.unwrap_or(state.layer_z);
    if !super::travel_will_move_z(state, z) {
        let feedrate = state.pointwise_travel_feedrate([point.x, point.y, live_z]);
        let nominal = live_z - state.lifted_amount;
        state.lifted_amount -= z - nominal;
        if state.lifted_amount.abs() < 1e-4 {
            state.lifted_amount = 0.0;
            state.lifted = false;
        }
        output.extend_from_slice(
            format!(
                "G1 {} F{}\n",
                state.xy_words((point.x, point.y), None, state.precision()),
                state.feedrate.format(feedrate)
            )
            .as_bytes(),
        );
        state.current_feedrate = feedrate;
        return;
    }
    let feedrate = final_travel_feedrate(state, [point.x, point.y, z]);
    state.lifted = false;
    state.lifted_amount = 0.0;
    state.template_lifted = false;
    let precision = state.configured_precision();
    if state.positioned {
        crate::project_slice::gcode_emit::motion::path::travel_emit::xyz_with_comment(
            output,
            state,
            crate::Point3d::new(point.x, point.y, z),
            feedrate,
            comment,
        );
        state.current_feedrate = feedrate;
    } else {
        crate::project_slice::gcode_emit::motion::path::travel_emit::xy_with_comment(
            output,
            state,
            (point.x, point.y),
            feedrate,
            (comment, precision.clone()),
        );
        let z_feedrate = crate::project_slice::gcode_emit::motion::travel::lift_z_feedrate(state);
        output.extend_from_slice(
            format!(
                "G1 Z{} F{}{comment}\n",
                precision.axis(z),
                state.feedrate.format(z_feedrate)
            )
            .as_bytes(),
        );
        state.current_feedrate = z_feedrate;
        state.record_z(z);
    }
}

/// Emit `route[1..]` — the detour waypoints after the first approach
/// move.
pub(super) fn emit_detour_waypoints(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    route: &[arc::Point],
    slope_start_z: Option<f64>,
    route_comment: &str,
) {
    for (index, point) in route[1..].iter().enumerate() {
        let last = index + 1 == route.len() - 1;
        if last && let Some(z) = slope_start_z {
            // The final leg is an ordinary (non-forced) `travel_to_xyz`
            // (`GCode.cpp:7493-7497`): with `abs(delta(2)) < EPSILON`
            // it collapses to the commentless XY branch
            // (`GCodeWriter.cpp:927`, `libslic3r.h:52`) and keeps the
            // writer z + lift state untouched.
            // Upstream `will_move_z` (`GCodeWriter.cpp:916-928`): a
            // lifted nozzle treats a z inside [pos-lifted, pos] as
            // no-move; only WITHOUT positive lift does the bare
            // `abs(delta) < EPSILON` shortcut apply.
            let live_z = state.writer_z.unwrap_or(state.layer_z);
            let nominal_z = live_z - state.lifted_amount;
            let no_z_move = if state.lifted_amount > 0.0 {
                z >= nominal_z && z <= live_z
            } else {
                (z - live_z).abs() < 1e-4
            };
            let feedrate = if no_z_move {
                state.pointwise_travel_feedrate([point.x, point.y, live_z])
            } else {
                final_travel_feedrate(state, [point.x, point.y, z])
            };
            if no_z_move {
                output.extend_from_slice(
                    format!(
                        "G1 {} F{}\n",
                        state.xy_words((point.x, point.y), None, state.precision()),
                        state.feedrate.format(feedrate)
                    )
                    .as_bytes(),
                );
            } else {
                output.extend_from_slice(
                    format!(
                        "G1 {} F{}{route_comment}\n",
                        state.xy_words((point.x, point.y), Some(z), state.configured_precision()),
                        state.feedrate.format(feedrate)
                    )
                    .as_bytes(),
                );
                state.record_z(z);
                // The final leg's `travel_to_xyz` cancels the lift
                // state (`GCodeWriter.cpp:782-785`) — the nozzle
                // already reached its travel destination; without
                // this, `restate` emits a second descent to the same z.
                state.lifted = false;
                state.lifted_amount = 0.0;
                state.template_lifted = false;
            }
            state.current_feedrate = feedrate;
        } else {
            let feedrate = state.pointwise_travel_feedrate([
                point.x,
                point.y,
                state.writer_z.unwrap_or(state.layer_z),
            ]);
            output.extend_from_slice(
                format!(
                    "G1 {} F{}{route_comment}\n",
                    state.xy_words((point.x, point.y), None, state.precision()),
                    state.feedrate.format(feedrate)
                )
                .as_bytes(),
            );
            state.current_feedrate = feedrate;
        }
        state.x = point.x;
        state.y = point.y;
    }
}
