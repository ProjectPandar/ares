//! `Plater::calib_max_vol_speed` arithmetic (`Plater.cpp:17741-17821`,
//! `GCode.cpp:6854-6858`).

use crate::SliceError;

/// `Plater.cpp:17776`: the filament volumetric speed is raised to at least 200.
pub(crate) const MIN_FILAMENT_MAX_VOLUMETRIC_SPEED: f64 = 200.0;

/// `Plater.cpp:17764-17765`: `line_width = nozzle * 1.75`, `layer_height = nozzle * 0.8`.
pub(crate) fn line_width(nozzle_diameter: f64) -> f64 {
    nozzle_diameter * 1.75
}

pub(crate) fn layer_height(nozzle_diameter: f64) -> f64 {
    nozzle_diameter * 0.8
}

/// `Plater.cpp:17805-17808`: `(end - start + 1) / step`.
pub(crate) fn cut_height(start: f64, end: f64, step: f64) -> f64 {
    (end - start + 1.0) / step
}

/// `Plater.cpp:17815-17818`: `Flow(line_width, layer_height, nozzle).mm3_per_mm() * flow_ratio`.
pub(crate) fn speed_scale(
    line_width: f64,
    layer_height: f64,
    filament_flow_ratio: f64,
) -> Result<f64, SliceError> {
    Ok(
        crate::project_slice::calibration_flow_volume(line_width, layer_height)?
            * filament_flow_ratio,
    )
}

/// `GCode.cpp:6855-6856`: `round(start + max(0, calib_z) * step)`.
pub(crate) fn outer_wall_speed(start: f64, step: f64, calib_z: f64) -> f64 {
    (start + calib_z.max(0.0) * step).round()
}
