//! Collision-volume travel avoidance
//! (`ExclusionVolumeTravelAvoidance.cpp`, `GCode.cpp:10435-10620`).

use super::EmitState;
use crate::bed_exclusion::get_bed_excluded_regions_by_extruder;
use crate::geometry::{CoordinateScale, Point, Polygon};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{BedExcludeVolumeMode, DynamicPrintConfig, SliceError};

mod geometry;
mod scan;

pub(in crate::project_slice::gcode_emit) use geometry::Volumes;

pub(in crate::project_slice::gcode_emit) struct StartupPosition {
    x: f64,
    y: f64,
    z: f64,
    z_known: bool,
}

pub(in crate::project_slice::gcode_emit) fn build_volumes(
    traversal: &PreparedPostClassicTraversal,
    bed_shape: Option<&Polygon>,
) -> Result<Option<Volumes>, SliceError> {
    let settings = &traversal.resolved.views.full;
    let printer = &settings.printer.remaining;
    let configured = if printer.bed_exclude_volume_mode == BedExcludeVolumeMode::PerExtruder {
        printer
            .extruder_bed_exclude_volumes
            .0
            .iter()
            .any(|spec| has_nonempty_string(spec))
    } else {
        has_nonempty_string(&printer.bed_exclude_volumes.0)
    };
    if !configured {
        return Ok(None);
    }
    let config = DynamicPrintConfig::new(settings)?;
    let regions = get_bed_excluded_regions_by_extruder(&config);
    let nozzle_diameters = &settings.project.print.nozzle_diameter.0;
    let max_diameter = nozzle_diameters
        .iter()
        .map(|diameter| diameter.0)
        .fold(0.0, f64::max);
    let offsets: Vec<(f64, f64)> = settings
        .project
        .print
        .extruder_offset
        .0
        .iter()
        .map(|point| (point.x, point.y))
        .collect();
    let plate_origin = traversal.project.plate_origin();
    geometry::build(geometry::Input {
        regions_by_extruder: regions,
        max_nozzle_diameter: max_diameter,
        nozzle_count: nozzle_diameters.len(),
        extruder_offsets: &offsets,
        plate_origin,
        base_bed: bed_shape,
        scale: traversal.scale,
    })
}

fn has_nonempty_string(value: &str) -> bool {
    value
        .chars()
        .any(|c| !c.is_ascii_whitespace() && c != '\u{0b}')
}

pub(in crate::project_slice::gcode_emit) fn capture_startup_position(
    output: &[u8],
    state: &mut EmitState,
) {
    if state.last_position_defined {
        return;
    }
    let startup = scan::scan(output, state.options.gcode_flavor);
    if !startup.xy_known {
        return;
    }
    let [offset_x, offset_y] = state.xy_offset_f32();
    state.pending_start_position = Some(StartupPosition {
        x: startup.x + f64::from(offset_x),
        y: startup.y + f64::from(offset_y),
        z: startup.z,
        z_known: startup.z_known,
    });
}

fn active_volumes(state: &EmitState) -> Option<(usize, CoordinateScale)> {
    let volumes = state.exclusion_volumes.as_ref()?;
    if !state.extruder_selected {
        return None;
    }
    let extruder_id = state.extruders.active_physical();
    (extruder_id < volumes.nozzle_count() && volumes.has_regions(extruder_id))
        .then_some((extruder_id, volumes.scale))
}

pub(in crate::project_slice::gcode_emit) fn point_to_gcode(
    local: Point,
    state: &EmitState,
    scale: CoordinateScale,
) -> (f64, f64) {
    (
        (scale.unscale(local.x()) + state.origin.0) - state.extruder_offset.0,
        (scale.unscale(local.y()) + state.origin.1) - state.extruder_offset.1,
    )
}

fn to_gcode_point(local: Point, state: &EmitState, scale: CoordinateScale) -> Point {
    let (x, y) = point_to_gcode(local, state, scale);
    Point::new(
        scale
            .checked_scale_rounded(x)
            .expect("exclusion gcode point stays in coord_t range"),
        scale
            .checked_scale_rounded(y)
            .expect("exclusion gcode point stays in coord_t range"),
    )
}

fn pending_start_applies(state: &EmitState) -> bool {
    !state.last_position_defined && !state.positioned && state.pending_start_position.is_some()
}

pub(in crate::project_slice::gcode_emit) fn travel_start_local(
    state: &EmitState,
    local: Point,
) -> Point {
    if pending_start_applies(state)
        && let Some(pending) = &state.pending_start_position
    {
        let offset = if state.extruder_selected {
            state.extruder_offset
        } else {
            (0.0, 0.0)
        };
        return Point::new(
            ((pending.x - state.origin.0 + offset.0) / state.scale_factor) as i64,
            ((pending.y - state.origin.1 + offset.1) / state.scale_factor) as i64,
        );
    }
    local
}

pub(in crate::project_slice::gcode_emit) fn local_to_gcode_points(
    state: &EmitState,
    points: &[Point],
) -> Option<Vec<(f64, f64)>> {
    let scale = state.exclusion_volumes.as_ref()?.scale;
    Some(
        points
            .iter()
            .map(|&point| point_to_gcode(point, state, scale))
            .collect(),
    )
}

fn prepare_local_path(state: &EmitState, local_path: &[Point]) -> Vec<Point> {
    if pending_start_applies(state) {
        let mut path = Vec::with_capacity(local_path.len());
        path.push(travel_start_local(state, local_path[0]));
        path.extend_from_slice(&local_path[1..]);
        return path;
    }
    local_path.to_vec()
}

fn to_local_point(gcode: Point, state: &EmitState, scale: CoordinateScale) -> Point {
    let offset = if state.extruder_selected {
        state.extruder_offset
    } else {
        (0.0, 0.0)
    };
    let x = (scale.unscale(gcode.x()) - state.origin.0) + offset.0;
    let y = (scale.unscale(gcode.y()) - state.origin.1) + offset.1;
    Point::new(
        scale
            .checked_scale(x)
            .expect("exclusion gcode path stays in coord_t range"),
        scale
            .checked_scale(y)
            .expect("exclusion gcode path stays in coord_t range"),
    )
}

fn planned_travel_z(state: &EmitState, destination_xy: (f64, f64), target_z: f64) -> (f64, f64) {
    let writer_z = state.writer_z.unwrap_or(0.0);
    let to_lift = if state.pending_lift.is_some() {
        state.options.z_hop
    } else {
        0.0
    };
    if to_lift.abs() > 1e-4 {
        let mut destination_z = target_z;
        if (!state.positioned
            || (state.x, state.y, writer_z) != (destination_xy.0, destination_xy.1, target_z))
            && to_lift + writer_z > target_z
        {
            destination_z = to_lift + writer_z;
        }
        (writer_z, destination_z)
    } else if !state.layer_change_travel_pending && !super::tower::will_move_z(state, target_z) {
        (writer_z, writer_z)
    } else {
        (writer_z, target_z)
    }
}

/// `GCode.cpp:10489-10516`: route a local travel path around active collision
/// volumes and return the replacement local path when upstream reroutes it.
pub(in crate::project_slice::gcode_emit) fn route_travel(
    state: &mut EmitState,
    local_path: &[Point],
    target_z: f64,
    include_planned_lift: bool,
) -> Result<Option<Vec<Point>>, SliceError> {
    if local_path.len() < 2 {
        return Ok(None);
    }
    let Some((extruder_id, scale)) = active_volumes(state) else {
        return Ok(None);
    };
    let mut local = prepare_local_path(state, local_path);
    local.dedup();
    if local.len() < 2 {
        return Ok(None);
    }
    let gcode: Vec<Point> = local
        .iter()
        .map(|&point| to_gcode_point(point, state, scale))
        .collect();
    let nominal_writer_z = state.writer_z.unwrap_or(0.0) - state.lifted_amount;
    let (route_start_z, route_end_z) = if include_planned_lift {
        let destination_xy = point_to_gcode(
            *local.last().expect("checked at least two points"),
            state,
            scale,
        );
        planned_travel_z(state, destination_xy, target_z)
    } else {
        let start_z_override = if pending_start_applies(state)
            && let Some(pending) = &state.pending_start_position
            && pending.z_known
        {
            Some(pending.z)
        } else {
            None
        };
        (start_z_override.unwrap_or(nominal_writer_z), target_z)
    };
    let rerouted = {
        let Some(volumes) = state.exclusion_volumes.as_mut() else {
            return Ok(None);
        };
        volumes.route(extruder_id, &gcode, route_start_z, route_end_z)?
    };
    let Some(rerouted) = rerouted else {
        return Ok(None);
    };
    let mut path: Vec<Point> = rerouted
        .into_iter()
        .map(|point| to_local_point(point, state, scale))
        .collect();
    path.dedup();
    if path.len() < 2 {
        return Ok(None);
    }
    Ok(Some(path))
}
