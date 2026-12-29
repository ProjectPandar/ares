//! Local cursor and wipe translation from `GCode.cpp::set_origin` (5659-5669).

use super::{
    EmitState, LiftMode, append_object_start, arc, begin_path_travel, exclusion, path, tower,
    travel,
};
use crate::{
    DynamicPrintConfig, SliceError,
    arrangement::{
        imex::BoundingBoxf,
        imex_zones::{IMEX_PRIMARY_MODE, compute_imex_zone_layout},
    },
    geometry::Point,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

/// Print.cpp:4008–4016,4527–4541 installs the primary-zone shift on the writer.
pub(in crate::project_slice::gcode_emit) fn writer_xy_offset(
    traversal: &PreparedPostClassicTraversal,
) -> Result<(f64, f64), SliceError> {
    let plate_origin = traversal.project.plate_origin();
    let settings = &traversal.resolved.views.full;
    let printer = &settings.printer;
    if !printer.gcode.is_imex.0
        || !printer.remaining.imex_firmware_managed_zones.0
        || traversal.objects.is_empty()
    {
        return Ok(plate_origin);
    }
    let (first, _) = traversal.print_object_config(0);
    let mode = &first.object.imex_parallel_mode.0;
    if mode.is_empty() || mode == IMEX_PRIMARY_MODE {
        return Ok(plate_origin);
    }
    let Some((first_point, points)) = printer.remaining.printable_area.0.split_first() else {
        return Ok(plate_origin);
    };
    let bed = points.iter().fold(
        BoundingBoxf {
            min: [first_point.x, first_point.y],
            max: [first_point.x, first_point.y],
        },
        |bounds, point| BoundingBoxf {
            min: [bounds.min[0].min(point.x), bounds.min[1].min(point.y)],
            max: [bounds.max[0].max(point.x), bounds.max[1].max(point.y)],
        },
    );
    let printer_config = DynamicPrintConfig::new(settings)?;
    let layout = compute_imex_zone_layout(&printer_config, mode, "", bed);
    Ok(layout.primary_zone_box.map_or(plate_origin, |zone| {
        (
            plate_origin.0 + (zone.min[0] + zone.max[0]) * 0.5,
            plate_origin.1 + (zone.min[1] + zone.max[1]) * 0.5,
        )
    }))
}

pub(in crate::project_slice::gcode_emit) fn set_origin(state: &mut EmitState, origin: (f64, f64)) {
    let origin = state
        .belt
        .as_ref()
        .map_or(origin, |belt| belt.origin(origin));
    set_projected_origin(state, origin);
}

pub(in crate::project_slice::gcode_emit) fn set_projected_origin(
    state: &mut EmitState,
    origin: (f64, f64),
) {
    // Point3's double constructor rounds the scaled translation (`Point.hpp:280`).
    let translation = (
        ((state.origin.0 - origin.0) / state.scale_factor).round() as i64,
        ((state.origin.1 - origin.1) / state.scale_factor).round() as i64,
    );
    state.last_scaled_position.0 += translation.0;
    state.last_scaled_position.1 += translation.1;
    for point in &mut state.wipe_path {
        // Wipe points represent upstream scaled integers, not writer coordinates.
        point.x = ((point.x / state.scale_factor).round() as i64 + translation.0) as f64
            * state.scale_factor;
        point.y = ((point.y / state.scale_factor).round() as i64 + translation.1) as f64
            * state.scale_factor;
    }
    state.origin = origin;
    state.offset = (
        origin.0 - state.extruder_offset.0,
        origin.1 - state.extruder_offset.1,
    );
}

/// GCode.cpp:4689–4690 requests the clearance Z, then travels to (0, 0)
/// with the new filament active. A tool template may leave XY unclear.
pub(in crate::project_slice::gcode_emit) fn travel_to_changed_tool_origin(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    max_layer_z: f64,
) -> Result<(), SliceError> {
    let travel_z = max_layer_z + state.options.z_hop;
    // `GCode.cpp:4710-4715 (v2.5.5)`: after a filament change, never
    // descend below the height the change G-code left the nozzle at, and
    // always write that Z.
    let travel_z = state
        .writer_z
        .map_or(travel_z, |writer_z| travel_z.max(writer_z));
    tower::writer_z(output, state, travel_z, "", true);
    let straight = origin_straight_path(state);
    begin_path_travel(output, state, "", local_path_length_scaled(&straight));
    travel_to_origin(output, state)
}

pub(in crate::project_slice::gcode_emit) fn travel_to_same_tool_origin(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    max_layer_z: f64,
) -> Result<(), SliceError> {
    travel::transition_retract(output, state);
    tower::writer_z(output, state, max_layer_z + state.options.z_hop, "", false);
    begin_path_travel(output, state, "", f64::INFINITY);
    travel_to_origin(output, state)
}

fn origin_start(state: &EmitState) -> Point {
    let fallback = Point::new(state.last_scaled_position.0, state.last_scaled_position.1);
    if state.exclusion_volumes.is_some() {
        exclusion::travel_start_local(state, fallback)
    } else {
        fallback
    }
}

fn route_origin(
    state: &EmitState,
    start: Point,
    end: Point,
    require_clear: bool,
) -> Result<Option<Vec<Point>>, SliceError> {
    let Some(boundary) = &state.origin_boundary else {
        return Ok(None);
    };
    if !state.options.reduce_crossing_wall || (require_clear && !state.positioned) {
        return Ok(None);
    }
    let scale = boundary.scale;
    let origin_scaled = Point::new(
        scale.checked_scale(state.origin.0).ok_or_else(|| {
            SliceError::InvalidInput("avoid-crossing endpoint out of range".into())
        })?,
        scale.checked_scale(state.origin.1).ok_or_else(|| {
            SliceError::InvalidInput("avoid-crossing endpoint out of range".into())
        })?,
    );
    let path = super::route_origin_external(
        start,
        end,
        boundary,
        origin_scaled,
        state.options.max_travel_detour_distance,
    )?;
    Ok(Some(path))
}

fn origin_straight_path(state: &EmitState) -> Vec<Point> {
    vec![origin_start(state), Point::new(0, 0)]
}

fn local_path_length_scaled(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x() - pair[0].x()) as f64;
            let dy = (pair[1].y() - pair[0].y()) as f64;
            dx.hypot(dy)
        })
        .sum()
}

fn origin_needs_retraction(points: &[Point], state: &EmitState) -> bool {
    local_path_length_scaled(points) >= state.options.retraction_minimum_travel / state.scale_factor
}

/// `GCodeWriter.cpp:980–1140`: consume the lift before choosing XY or XYZ.
fn travel_to_origin(output: &mut Vec<u8>, state: &mut EmitState) -> Result<(), SliceError> {
    let nominal_z = state.layer_z;
    let start = origin_start(state);
    let end = Point::new(0, 0);
    let mut path = route_origin(state, start, end, true)?.unwrap_or_else(|| vec![start, end]);
    if state.exclusion_volumes.is_some()
        && let Some(routed) = exclusion::route_travel(state, &path, nominal_z, false)
    {
        path = routed;
    }
    let needs_retraction = origin_needs_retraction(&path, state);
    if needs_retraction {
        let last_before = state.last_scaled_position;
        travel::retract_for_origin_travel(output, state);
        let moved = state.last_scaled_position != last_before;
        if moved {
            let new_start = origin_start(state);
            path =
                route_origin(state, new_start, end, false)?.unwrap_or_else(|| vec![new_start, end]);
            if state.exclusion_volumes.is_some()
                && let Some(routed) = exclusion::route_travel(state, &path, nominal_z, true)
            {
                path = routed;
            }
        } else if state.exclusion_volumes.is_some()
            && let Some(routed) = exclusion::route_travel(state, &path, nominal_z, true)
        {
            path = routed;
        }
    } else {
        state.wipe_path.clear();
    }
    append_object_start(output, state);
    let comment = if state.options.gcode_comments {
        " ; move to origin position for next object"
    } else {
        ""
    };
    if path.len() > 2 {
        let gcode = exclusion::local_to_gcode_points(state, &path).unwrap_or_else(|| {
            path.iter()
                .map(|&point| {
                    (
                        point.x() as f64 * state.scale_factor + state.origin.0
                            - state.extruder_offset.0,
                        point.y() as f64 * state.scale_factor + state.origin.1
                            - state.extruder_offset.1,
                    )
                })
                .collect()
        });
        if let Some(&(x, y)) = gcode.get(1) {
            emit_origin_leg(output, state, x, y, (comment, nominal_z));
            state.layer_change_travel_pending = false;
            state.x = x;
            state.y = y;
            state.positioned = true;
            let precision = state.configured_precision();
            for &(x, y) in &gcode[2..] {
                let live_z = state.writer_z.unwrap_or(nominal_z);
                let feedrate = state.pointwise_travel_feedrate([x, y, live_z]);
                path::xy_with_comment(
                    output,
                    state,
                    (x, y),
                    feedrate,
                    (comment, precision.clone()),
                );
                state.x = x;
                state.y = y;
                state.current_feedrate = feedrate;
            }
        }
    } else {
        let (x, y) = state.offset;
        emit_origin_leg(output, state, x, y, (comment, nominal_z));
        state.layer_change_travel_pending = false;
        state.positioned = true;
    }
    state.template_lifted = false;
    state.last_scaled_position = (0, 0);
    state.last_position_defined = true;
    state.pending_start_position = None;
    state.origin_boundary = None;
    Ok(())
}

fn origin_feedrate(state: &EmitState, x: f64, y: f64, z: f64, first_layer_speed: bool) -> f64 {
    if state.belt.is_some() {
        state.pointwise_travel_feedrate([x, y, z])
    } else if first_layer_speed {
        state.travel_feedrate
    } else {
        state.options.travel_feedrate
    }
}

fn emit_origin_leg(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    x: f64,
    y: f64,
    context: (&str, f64),
) {
    let (comment, nominal_z) = context;
    let live_z = state.writer_z.unwrap_or(nominal_z);
    let destination_z = if !state.positioned
        && let Some(pending) = state.pending_lift
        && matches!(pending.mode, LiftMode::Slope | LiftMode::Spiral)
        && pending.amount > travel::EPSILON
    {
        // GCodeWriter.cpp:1013–1066: slope and spiral need a clear XY source.
        state.pending_lift = None;
        let raised = nominal_z.max(live_z + pending.amount);
        state.lifted_amount = raised - nominal_z;
        state.lifted = state.lifted_amount > 0.0;
        Some(raised)
    } else {
        travel::emit_pending_lift(output, arc::Point { x, y }, nominal_z, state, comment)
    };
    let z = destination_z.unwrap_or(nominal_z);
    let move_z = state.layer_change_travel_pending
        || destination_z.is_some()
        || tower::will_move_z(state, z);
    let feed_z = if move_z { nominal_z } else { live_z };
    let feedrate = origin_feedrate(state, x, y, feed_z, destination_z.is_some() || !move_z);
    let precision = state.configured_precision();
    let xy_delta = ((x - state.x).powi(2) + (y - state.y).powi(2)).sqrt();
    let descend_after_xy = state.lifted_amount > travel::EPSILON
        && z < live_z - travel::EPSILON
        && state.positioned
        && xy_delta > travel::EPSILON
        && destination_z.is_none();
    if !move_z {
        path::xy_with_comment(output, state, (x, y), feedrate, ("", precision));
        tower::update_lift_without_z_move(state, z);
        state.current_feedrate = feedrate;
    } else if descend_after_xy {
        let feedrate = origin_feedrate(state, x, y, z, false);
        path::descend_after_xy(output, state, (x, y, z), feedrate, comment);
    } else if state.positioned || state.belt.is_some() {
        // `GCodeWriter::travel_to_xyz` (`GCodeWriter.cpp:1113-1129`): a
        // mapped/belt frame emits one full XYZ move even when the position
        // is unknown; only unmapped Cartesian splits XY and Z.
        path::xyz_with_comment(
            output,
            state,
            crate::Point3d::new(x, y, z),
            feedrate,
            comment,
        );
        state.current_feedrate = feedrate;
        if destination_z.is_none() {
            state.lifted_amount = 0.0;
            state.lifted = false;
        }
    } else {
        // GCodeWriter.cpp:1123–1129: after custom tool G-code, XY then Z.
        path::xy_with_comment(output, state, (x, y), feedrate, (comment, precision));
        state.x = x;
        state.y = y;
        let lift = state.lifted_amount;
        tower::writer_z(output, state, z, comment.trim_start_matches(" ; "), true);
        if destination_z.is_some() {
            state.lifted_amount = lift;
            state.lifted = lift > 0.0;
        }
    }
}
