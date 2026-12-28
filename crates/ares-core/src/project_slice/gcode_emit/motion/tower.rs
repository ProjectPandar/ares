//! `GCode.cpp::WipeTowerIntegration::append_tcr2` live writer operations.
use super::{EmitState, LayerGeometry, arc, path, travel};
use crate::geometry::CoordinateScale;

pub(in crate::project_slice::gcode_emit) fn unlift(output: &mut Vec<u8>, state: &mut EmitState) {
    travel::unlift(output, state);
}

pub(in crate::project_slice::gcode_emit) fn retract(output: &mut Vec<u8>, state: &mut EmitState) {
    travel::retract_and_wipe(output, state);
    if state.spiral_vase {
        travel::append_spiral_vase(output, state);
    } else {
        travel::schedule_normal(state);
    }
    state.extruder.retracted = true;
}

/// `append_tcr2`'s approach retract (`GCode.cpp:1717-1728`), lifting with the configured hop type.
pub(in crate::project_slice::gcode_emit) fn approach_retract(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    travel::retract_and_wipe(output, state);
    if state.spiral_vase {
        travel::append_spiral_vase(output, state);
    } else {
        travel::schedule_tower_approach(state);
    }
    state.extruder.retracted = true;
}

/// `GCode.cpp:1729-1733`, after the caller's retract: the travel to the tower, through the grid
/// waypoints `route` plans from the position the retract's wipe leaves (`travel_to_tower_gap`).
pub(in crate::project_slice::gcode_emit) fn travel_to(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    (point, route): (
        [f32; 2],
        impl FnOnce(&EmitState) -> Result<Vec<[i64; 2]>, crate::SliceError>,
    ),
    geometry: LayerGeometry<'_>,
    unretract_on_arrival: bool,
) -> Result<(), crate::SliceError> {
    state.use_external_mp_once = true;
    for [x, y] in route(state)? {
        path::tower_travel(
            output,
            state,
            (x, y),
            geometry,
            (
                path::TowerTravelZ::Layer,
                path::TowerTravelComment::WipeTower,
            ),
        )?;
    }
    let point = object_point(point, state, geometry.scale);
    path::tower_travel(
        output,
        state,
        point,
        geometry,
        (
            path::TowerTravelZ::Layer,
            path::TowerTravelComment::WipeTower,
        ),
    )?;
    travel::unlift(output, state);
    if unretract_on_arrival {
        travel::unretract(output, state);
    }
    Ok(())
}

/// `GCode.cpp:1782–1789`: in-place entry without an extra unlift or unretract.
pub(in crate::project_slice::gcode_emit) fn entry_travel(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    [start, destination]: [[i64; 2]; 2],
    route: impl FnOnce(&EmitState) -> Result<Vec<[i64; 2]>, crate::SliceError>,
    geometry: LayerGeometry<'_>,
) -> Result<(), crate::SliceError> {
    state.last_scaled_position = (start[0], start[1]);
    state.last_position_defined = true;
    state.pending_start_position = None;
    state.use_external_mp_once = true;
    let mut travel = Vec::new();
    for [x, y] in route(state)? {
        path::tower_travel(
            &mut travel,
            state,
            (x, y),
            geometry,
            (
                path::TowerTravelZ::Type2Entry,
                path::TowerTravelComment::WipeTower,
            ),
        )?;
    }
    path::tower_travel(
        &mut travel,
        state,
        (destination[0], destination[1]),
        geometry,
        (
            path::TowerTravelZ::Type2Entry,
            path::TowerTravelComment::WipeTower,
        ),
    )?;
    if !travel.is_empty() && !travel.ends_with(b"\n") {
        travel.push(b'\n');
    }
    output.extend_from_slice(&travel);
    state.last_scaled_position = (destination[0], destination[1]);
    Ok(())
}

pub(in crate::project_slice::gcode_emit) fn change_z(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    z: f64,
    comment: &str,
    unretract_on_arrival: bool,
) {
    travel::plain_retract(output, state);
    writer_z(output, state, z, comment, false);
    if unretract_on_arrival {
        travel::unretract(output, state);
    }
}

pub(in crate::project_slice::gcode_emit) fn restore_z(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    z: f64,
) {
    writer_z(output, state, z, "Force restore layer Z", true);
    state.record_z(z);
    travel::unlift(output, state);
    travel::unretract(output, state);
}

pub(in crate::project_slice::gcode_emit) fn will_move_z(state: &EmitState, z: f64) -> bool {
    let current = state.writer_z.unwrap_or(0.0);
    if state.lifted_amount > 0.0 {
        z < current - state.lifted_amount || z > current
    } else {
        (z - current).abs() >= 1e-4
    }
}

pub(in crate::project_slice::gcode_emit) fn writer_z(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    z: f64,
    comment: &str,
    force: bool,
) {
    if !force && !will_move_z(state, z) {
        update_lift_without_z_move(state, z);
        return;
    }
    let feedrate = if state.belt.is_some() {
        travel::lift_z_feedrate_at(state, z)
    } else {
        travel::lift_z_feedrate(state)
    };
    // `GCodeWriter.hpp:266-267`: empty descriptions never emit a comment.
    let comment = if state.options.gcode_comments && !comment.is_empty() {
        format!(" ; {comment}")
    } else {
        String::new()
    };
    let words = state.z_words(z);
    output.extend_from_slice(
        format!("G1 {words} F{}{comment}\n", state.feedrate.format(feedrate)).as_bytes(),
    );
    state.record_z(z);
    state.current_feedrate = feedrate;
    state.lifted_amount = 0.0;
    state.lifted = false;
    state.template_lifted = false;
}

pub(super) fn update_lift_without_z_move(state: &mut EmitState, nominal_z: f64) {
    // GCodeWriter.cpp:1096–1105,1161–1166 adjusts the nominal Z without moving.
    let lift = state.writer_z.unwrap_or(0.0) - nominal_z;
    state.lifted_amount = if lift.abs() < 1e-4 { 0.0 } else { lift };
    state.lifted = state.lifted_amount > 0.0;
}

pub(in crate::project_slice::gcode_emit) fn finish(
    state: &mut EmitState,
    scale: CoordinateScale,
    end: [f32; 2],
    wipe: impl IntoIterator<Item = [f32; 2]>,
) {
    set_exit_position(state, scale, end);
    // Type2 includes the plate origin in the wipe path (GCode.cpp:1973).
    let [dx, dy] = state.xy_offset_f32();
    prepare_wipe(
        state,
        scale,
        wipe.into_iter().map(|[x, y]| [x + dx, y + dy]),
    );
    state.use_external_mp_once = true;
}

/// Type 1 `nozzle_change` updates `GCode::m_last_pos` and the wipe path
/// without calling `writer().travel_to_xy(...)` or `use_external_mp_once()`
/// (`GCode.cpp:1252-1255`).
pub(in crate::project_slice::gcode_emit) fn finish_nozzle_change(
    state: &mut EmitState,
    scale: CoordinateScale,
    end: [f32; 2],
    wipe: impl IntoIterator<Item = [f32; 2]>,
) {
    state.last_scaled_position = object_point(end, state, scale);
    state.last_position_defined = true;
    state.pending_start_position = None;
    let [dx, dy] = state.xy_offset_f32();
    prepare_wipe(
        state,
        scale,
        wipe.into_iter().map(|[x, y]| [x + dx, y + dy]),
    );
}

pub(in crate::project_slice::gcode_emit) fn set_exit_position(
    state: &mut EmitState,
    scale: CoordinateScale,
    end: [f32; 2],
) {
    // The discarded writer XY move does not subtract nozzle offsets; it adds the plate origin
    // (`GCode.cpp:1643-1645,1933-1934`).
    let [origin_x, origin_y] = state.xy_offset_f32();
    state.x = f64::from(end[0] + origin_x);
    state.y = f64::from(end[1] + origin_y);
    state.last_scaled_position = object_point(end, state, scale);
    state.last_position_defined = true;
    state.pending_start_position = None;
    state.positioned = true;
}

/// Same-height Type1 exits pass the transformed points directly (GCode.cpp:1655–1656).
pub(in crate::project_slice::gcode_emit) fn prepare_wipe(
    state: &mut EmitState,
    scale: CoordinateScale,
    wipe: impl IntoIterator<Item = [f32; 2]>,
) {
    state.wipe_path = wipe
        .into_iter()
        .map(|point| {
            let point = scaled_object_point(point, state, scale);
            arc::Point {
                x: scale.unscale(point.0),
                y: scale.unscale(point.1),
            }
        })
        .collect();
    state.wipe_start = Some(arc::Point {
        x: state.x,
        y: state.y,
    });
}

pub(in crate::project_slice::gcode_emit) fn change_layer(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    print_z: f64,
) {
    let z = print_z + state.options.z_offset;
    let current = state.writer_z.unwrap_or(0.0);
    let will_move = if state.lifted_amount > 0.0 {
        z < current - state.lifted_amount || z > current
    } else {
        (z - current).abs() >= 1e-4
    };
    state.pending_layer_retract = false;
    if state.options.retract_when_changing_layer && will_move {
        travel::retract_and_wipe(output, state);
        if state.spiral_vase {
            travel::append_spiral_vase(output, state);
        } else {
            travel::defer_layer_change_lift(state);
        }
        state.extruder.retracted = true;
    }
    super::append_exclude_end(output, state);
    state.layer_change_travel_pending = true;
    state.layer_chunk_index += 1;
    state.layer_z = z;
    state.record_z(z);
}

pub(in crate::project_slice::gcode_emit) fn type1_retract(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    toolchange: bool,
) {
    travel::retract_for_type1(output, state, toolchange);
}

/// `GCode.cpp:1231–1250`: nozzle-change start travel can stay at compacted tower Z.
pub(in crate::project_slice::gcode_emit) fn type1_travel(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    point: [f32; 2],
    geometry: LayerGeometry<'_>,
    target_z: Option<f64>,
) -> Result<(), crate::SliceError> {
    path::tower_travel(
        output,
        state,
        object_point(point, state, geometry.scale),
        geometry,
        (
            target_z.map_or(path::TowerTravelZ::Layer, path::TowerTravelZ::Explicit),
            path::TowerTravelComment::NozzleChangeStartPos,
        ),
    )
}

/// `wipe_tower_point_to_object_point` of a plate-frame tower point plus `plate_origin_2d`.
pub(in crate::project_slice::gcode_emit) fn object_point_grid(
    point: [f32; 2],
    state: &EmitState,
    scale: CoordinateScale,
) -> [i64; 2] {
    let (x, y) = object_point(point, state, scale);
    [x, y]
}

/// `GCode.cpp:1036-1043`: the `prime_tower_skip_points` polyline points are
/// grid `Point`s fed straight into `travel_to(p)` (`point_to_gcode`,
/// GCode.cpp:8124-8127) — rescaling them through `f32` shifts boundary
/// cases across the 3-decimal rounding of the next slope-lift top
/// (`GCodeWriter.cpp:685-770`).
pub(in crate::project_slice::gcode_emit) fn type1_travel_scaled(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    point: [i64; 2],
    geometry: LayerGeometry<'_>,
) -> Result<(), crate::SliceError> {
    path::tower_travel(
        output,
        state,
        (point[0], point[1]),
        geometry,
        (
            path::TowerTravelZ::Layer,
            path::TowerTravelComment::StartPos,
        ),
    )
}

pub(in crate::project_slice::gcode_emit) fn type1_unretract(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    extra: f64,
) {
    travel::unlift(output, state);
    travel::unretract_with_extra(output, state, extra);
}

/// Tower entry and exit positions include the plate origin.
fn object_point(point: [f32; 2], state: &EmitState, scale: CoordinateScale) -> (i64, i64) {
    let [origin_x, origin_y] = state.xy_offset_f32();
    let point = [point[0] + origin_x, point[1] + origin_y];
    scaled_object_point(point, state, scale)
}

/// `wipe_tower_point_to_object_point` (GCode.cpp:752–755).
fn scaled_object_point(point: [f32; 2], state: &EmitState, scale: CoordinateScale) -> (i64, i64) {
    (
        ((f64::from(point[0]) - state.origin.0) / scale.factor()).round() as i64,
        ((f64::from(point[1]) - state.origin.1) / scale.factor()).round() as i64,
    )
}
