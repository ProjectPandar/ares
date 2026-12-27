use crate::{
    SliceError, project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::value::{self, Value};

/// `GCode.cpp:760-774`: outer-wall volumetric speed for one filament,
/// its variant column, and its extruder column. Shared by the
/// persistent placeholder insert and the per-toolchange dynamic insert
/// (`GCode.cpp:4059-4062,11212`).
pub(in crate::project_slice::gcode_emit) fn outer_wall_volumetric_speed(
    traversal: &PreparedPostClassicTraversal,
    (filament, variant, extruder): (usize, usize, usize),
) -> Result<f64, SliceError> {
    let full = &traversal.resolved.views.full;
    let region = &full.process.region;
    let object = &full.process.object;
    let diameters = &full.filament.gcode.filament_diameter.0;
    let diameter = diameters.get(filament).unwrap_or(&diameters[0]).0;
    let absolute = |width| match width {
        crate::FloatOrPercent::Float(value) => value,
        crate::FloatOrPercent::Percent(value) => diameter * value.0 / 100.0,
    };
    let mut width = absolute(region.outer_wall_line_width) as f32;
    if width == 0.0 {
        let default_width = absolute(object.line_width) as f32;
        width = if default_width == 0.0 {
            diameter as f32
        } else {
            default_width
        };
    }
    let nozzle_diameters = &full.project.print.nozzle_diameter.0;
    let nozzle = nozzle_diameters
        .get(extruder)
        .unwrap_or(&nozzle_diameters[0])
        .0 as f32;
    let flow = crate::project_slice::perimeters::flow::build_nonbridging_flow(
        crate::FloatOrPercent::Float(f64::from(width)),
        object.layer_height.0 as f32,
        nozzle,
    )?;
    let maxima = &full.filament.gcode.filament_max_volumetric_speed.0;
    let maximum = maxima
        .get(variant)
        .or_else(|| maxima.first())
        .map_or(0.0_f32, |speed| speed.0 as f32);
    let speed = region.outer_wall_speed.get_at(extruder) as f32;
    let volumetric = (f64::from(speed) * flow.mm3_per_mm) as f32;
    let clamped = if volumetric > maximum {
        maximum
    } else {
        volumetric
    };
    Ok(f64::from(clamped))
}

pub(super) fn insert_outer_wall_volumetric_speed(
    config: &mut value::Config,
    traversal: &PreparedPostClassicTraversal,
    non_support: usize,
) -> Result<(), SliceError> {
    // GCode.cpp:4059-4062: the initial non-support filament.
    let full = &traversal.resolved.views.full;
    let value = outer_wall_volumetric_speed(
        traversal,
        (
            non_support,
            traversal.resolved.filament_config_index(non_support),
            crate::options::mapped_extruder_id(full, non_support),
        ),
    )?;
    config.insert("outer_wall_volumetric_speed", Value::number(value));
    Ok(())
}
