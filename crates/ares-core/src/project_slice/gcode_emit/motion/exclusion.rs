//! Typed refusal for unported collision-volume travel avoidance
//! (`ExclusionVolumeTravelAvoidance.cpp`).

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
    let startup = scan::scan(output);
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

fn active_volumes(state: &EmitState) -> Option<(&Volumes, usize)> {
    let volumes = state.exclusion_volumes.as_ref()?;
    if !state.extruder_selected {
        return None;
    }
    let extruder_id = state.extruders.active_physical();
    (extruder_id < volumes.nozzle_count() && volumes.has_regions(extruder_id))
        .then_some((volumes, extruder_id))
}

fn point_to_gcode(local: Point, state: &EmitState, scale: CoordinateScale) -> (f64, f64) {
    (
        (scale.unscale(local.x()) + state.origin.0) - state.extruder_offset.0,
        (scale.unscale(local.y()) + state.origin.1) - state.extruder_offset.1,
    )
}

fn to_gcode_point(local: Point, state: &EmitState, scale: CoordinateScale) -> Point {
    let (x, y) = point_to_gcode(local, state, scale);
    Point::new(
        (x / scale.factor()).round() as i64,
        (y / scale.factor()).round() as i64,
    )
}

fn prepare_gcode_path(
    state: &EmitState,
    scale: CoordinateScale,
    local_path: &[Point],
) -> (Vec<Point>, f64) {
    let nominal_start_z = state.writer_z.unwrap_or(0.0) - state.lifted_amount;
    let mut gcode = Vec::with_capacity(local_path.len());
    if !state.last_position_defined
        && !state.positioned
        && let Some(pending) = &state.pending_start_position
    {
        let offset = if state.extruder_selected {
            state.extruder_offset
        } else {
            (0.0, 0.0)
        };
        let local_start = Point::new(
            ((pending.x - state.origin.0 + offset.0) / state.scale_factor) as i64,
            ((pending.y - state.origin.1 + offset.1) / state.scale_factor) as i64,
        );
        gcode.push(to_gcode_point(local_start, state, scale));
        for &point in &local_path[1..] {
            gcode.push(to_gcode_point(point, state, scale));
        }
        let start_z = if pending.z_known {
            pending.z
        } else {
            nominal_start_z
        };
        return (gcode, start_z);
    }
    for &point in local_path {
        gcode.push(to_gcode_point(point, state, scale));
    }
    (gcode, nominal_start_z)
}

fn refusal() -> SliceError {
    SliceError::UnsupportedProjectFeature("bed_exclude_volumes travel avoidance".to_owned())
}

pub(in crate::project_slice::gcode_emit) fn check_travel(
    state: &EmitState,
    local_path: &[Point],
    end_z: f64,
) -> Result<(), SliceError> {
    if local_path.len() < 2 {
        return Ok(());
    }
    let Some((volumes, extruder_id)) = active_volumes(state) else {
        return Ok(());
    };
    let (gcode, start_z) = prepare_gcode_path(state, volumes.scale, local_path);
    if volumes.would_reroute(extruder_id, &gcode, start_z, end_z)? {
        return Err(refusal());
    }
    Ok(())
}

pub(in crate::project_slice::gcode_emit) fn check_planned_travel(
    state: &EmitState,
    local_path: &[Point],
    target_z: f64,
) -> Result<(), SliceError> {
    if local_path.len() < 2 {
        return Ok(());
    }
    let Some((volumes, extruder_id)) = active_volumes(state) else {
        return Ok(());
    };
    let scale = volumes.scale;
    let (gcode, _) = prepare_gcode_path(state, scale, local_path);
    let writer_z = state.writer_z.unwrap_or(0.0);
    let to_lift = if state.pending_lift.is_some() {
        state.options.z_hop
    } else {
        0.0
    };
    let destination = *local_path.last().expect("checked at least two points");
    let destination_xy = point_to_gcode(destination, state, scale);
    let (start_z, end_z) = if to_lift.abs() > 1e-4 {
        let mut destination_z = target_z;
        if (!state.positioned
            || (state.x, state.y, writer_z) != (destination_xy.0, destination_xy.1, target_z))
            && to_lift + writer_z > target_z
        {
            destination_z = to_lift + writer_z;
        }
        (writer_z, destination_z)
    } else if !state.layer_change_travel_pending && !will_move_z(state, target_z) {
        (writer_z, writer_z)
    } else {
        (writer_z, target_z)
    };
    if volumes.would_reroute(extruder_id, &gcode, start_z, end_z)? {
        return Err(refusal());
    }
    Ok(())
}

fn will_move_z(state: &EmitState, z: f64) -> bool {
    let position = state.writer_z.unwrap_or(state.layer_z);
    if state.lifted_amount > 0.0 {
        let nominal = position - state.lifted_amount;
        if z >= nominal && z <= position {
            return false;
        }
    } else if (position - z).abs() < 1e-4 {
        return false;
    }
    true
}
