//! `Plater::calib_retraction` arithmetic (`Plater.cpp:17823-17884`,
//! `GCode.cpp:6859-6866`).

/// `libslic3r.h:52` `EPSILON`.
pub(crate) const EPSILON: f64 = 1e-4;

/// `Plater.cpp:17842-17850`: the `float` layer height selected by nozzle.
pub(crate) fn layer_height(nozzle_diameter: f32) -> f32 {
    if nozzle_diameter <= 0.1 {
        0.05
    } else if nozzle_diameter <= 0.2 {
        0.1
    } else {
        0.2
    }
}

/// `Plater.cpp:17874-17879`: `1.0 + 0.4 + (end - start) / step - EPSILON`.
pub(crate) fn cut_height(start: f64, end: f64, step: f64) -> f64 {
    1.0 + 0.4 + (end - start) / step - EPSILON
}

/// `GCode.cpp:6860`: `start + floor(max(0, calib_z - 0.4)) * step`.
pub(crate) fn retraction_length(start: f64, step: f64, calib_z: f64) -> f64 {
    start + (calib_z - 0.4).max(0.0).floor() * step
}

/// `GCode.cpp:6864`: `; Calib_Retraction_tower: Z_HEIGHT: %g, length:%g\n`.
pub(crate) fn comment(calib_z: f64, length: f64) -> String {
    format!(
        "; Calib_Retraction_tower: Z_HEIGHT: {}, length:{}\n",
        crate::ostream::ostream(calib_z),
        crate::ostream::ostream(length)
    )
}
