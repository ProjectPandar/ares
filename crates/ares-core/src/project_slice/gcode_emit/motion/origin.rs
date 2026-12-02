//! Local cursor and wipe translation from `GCode.cpp::set_origin` (5659-5669).

use super::EmitState;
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
