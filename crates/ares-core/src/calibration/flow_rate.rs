//! Source-cited arithmetic of `Plater::calib_flowrate`
//! (`Plater.cpp:17270-17434`, `CalibUtils.cpp:196-230`). The preparation
//! session owns the object and preset writes; these helpers keep the
//! original `float`/`double` types and C-locale name parsing.

use crate::SliceError;

/// `Plater.cpp:17285`: `float xyScale = nozzle_diameter / 0.6`.
pub(crate) fn xy_scale(nozzle_diameter: f32) -> f32 {
    (f64::from(nozzle_diameter) / 0.6) as f32
}

/// `Plater.cpp:17288`: `double layer_height = nozzle_diameter / 2.0`.
pub(crate) fn layer_height(nozzle_diameter: f32) -> f64 {
    f64::from(nozzle_diameter) / 2.0
}

/// `Plater.cpp:17290`: `first_layer_height = max(initial_layer_print_height, layer_height)`.
pub(crate) fn first_layer_height(initial_layer_print_height: f64, layer_height: f64) -> f64 {
    initial_layer_print_height.max(layer_height)
}

/// `Plater.cpp:17299`: `float zscale = (first_layer_height + 9 * layer_height) / 2`.
pub(crate) fn z_scale(first_layer_height: f64, layer_height: f64) -> f64 {
    (first_layer_height + 9.0 * layer_height) / 2.0
}

/// `Plater.cpp:17364-17373`: skip `flowrate_`, turn a leading `m` into `-`
/// and parse the prefix with C `stof`; an unparsable name keeps `1.0f`.
pub(crate) fn parse_modifier(name: &str) -> f32 {
    if name.len() <= 9 {
        return 1.0;
    }
    let suffix = &name[9..];
    let text = match suffix.strip_prefix('m') {
        Some(rest) => format!("-{rest}"),
        None => suffix.to_owned(),
    };
    crate::options::cxx_stof(&text).unwrap_or(1.0)
}

/// `Plater.cpp:17377-17380`: linear `(cur_flowrate + modifier) / cur_flowrate`
/// in double; percent `1.0f + modifier / 100.f` in float.
pub(crate) fn flow_ratio(linear: bool, cur_flowrate: f64, modifier: f32) -> f64 {
    if linear {
        (cur_flowrate + f64::from(modifier)) / cur_flowrate
    } else {
        f64::from(1.0_f32 + modifier / 100.0_f32)
    }
}

/// `CalibUtils.cpp:196-230`: `Flow::mm3_per_mm()` for the requested width and
/// layer height (`Flow.cpp:207-237`).
pub(crate) fn flow_volume(line_width: f32, layer_height: f32) -> Result<f64, SliceError> {
    crate::project_slice::calibration_flow_volume(f64::from(line_width), f64::from(layer_height))
}

/// `CalibUtils.cpp:216-221`: the volumetric-speed cap for one extruder.
pub(crate) fn max_speed(
    filament_max_volumetric_speed: f64,
    cur_flowrate: f64,
    flow_volume: f64,
    linear: bool,
    pass: i32,
) -> f64 {
    if linear {
        filament_max_volumetric_speed
            / (flow_volume * (cur_flowrate + if pass == 2 { 0.035 } else { 0.05 }) / cur_flowrate)
    } else {
        filament_max_volumetric_speed / (flow_volume * if pass == 1 { 1.2 } else { 1.0 })
    }
}

/// `CalibUtils.cpp:224`: `std::floor(std::min(speed_opt->values[index], max_speed))`.
pub(crate) fn capped_speed(existing: f64, max_speed: f64) -> f64 {
    let chosen = if max_speed < existing {
        max_speed
    } else {
        existing
    };
    chosen.floor()
}
