//! Local cursor and wipe translation from `GCode.cpp::set_origin` (5659-5669).

use super::{
    EmitState, LiftMode, append_object_start, arc, begin_path_travel, path, tower, travel,
};
use crate::{
    DynamicPrintConfig, SliceError,
    arrangement::{
        imex::BoundingBoxf,
        imex_zones::{IMEX_PRIMARY_MODE, compute_imex_zone_layout},
    },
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
    tower::writer_z(output, state, max_layer_z + state.options.z_hop, "", false);
    let (dx, dy) = state.last_scaled_position;
    let distance = (dx as f64).hypot(dy as f64) * state.scale_factor;
    begin_path_travel(output, state, "", distance);
    if distance >= state.options.retraction_minimum_travel {
        travel::retract_for_origin_travel(output, state);
    }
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
    // The vase retract materializes its scheduled lift before the label flush.
    if state.spiral_vase && state.pending_lift.take().is_some() {
        let lift = state.options.z_hop;
        let raised = state.writer_z.unwrap_or(state.layer_z) + lift;
        tower::writer_z(output, state, raised, "lift Z", true);
        state.lifted_amount = lift;
        state.lifted = true;
    }
    travel_to_origin(output, state)
}

/// `GCodeWriter.cpp:980–1140`: consume the lift before choosing XY or XYZ.
fn travel_to_origin(output: &mut Vec<u8>, state: &mut EmitState) -> Result<(), SliceError> {
    let origin_path = [
        crate::geometry::Point::new(state.last_scaled_position.0, state.last_scaled_position.1),
        crate::geometry::Point::new(0, 0),
    ];
    crate::project_slice::gcode_emit::motion::exclusion::check_travel(
        state,
        &origin_path,
        state.layer_z,
    )?;
    crate::project_slice::gcode_emit::motion::exclusion::check_planned_travel(
        state,
        &origin_path,
        state.layer_z,
    )?;
    append_object_start(output, state);

    let (x, y) = state.offset;
    let comment = if state.options.gcode_comments {
        " ; move to origin position for next object"
    } else {
        ""
    };
    let nominal_z = state.layer_z;
    let live_z = state.writer_z.unwrap_or(nominal_z);

    let destination_z = if !state.positioned
        && matches!(state.pending_lift, Some(LiftMode::Slope | LiftMode::Spiral))
        && state.options.z_hop > travel::EPSILON
    {
        // GCodeWriter.cpp:1013–1066: slope and spiral need a clear XY source.
        state.pending_lift = None;
        let raised = nominal_z.max(live_z + state.options.z_hop);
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
    let feedrate = if state.belt.is_some() {
        state.pointwise_travel_feedrate([x, y, if move_z { nominal_z } else { live_z }])
    } else {
        state.options.travel_feedrate
    };
    let precision = state.configured_precision();
    if !move_z {
        path::xy_with_comment(output, state, (x, y), feedrate, ("", precision));
        tower::update_lift_without_z_move(state, z);
        state.current_feedrate = feedrate;
    } else if state.positioned {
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
    state.template_lifted = false;
    Ok(())
}
