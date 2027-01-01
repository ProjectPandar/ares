//! Input shaping frequency/damping calibration arithmetic
//! (`Plater.cpp:17970-18103`, `GCode.cpp:6868-6890`).

use crate::GCodeFlavor;

/// `libslic3r.h:52` `EPSILON`.
pub(crate) const EPSILON: f64 = 1e-4;
/// `Plater.cpp:17988,17993`: minimum machine junction deviation/jerk.
pub(crate) const MIN_JUNCTION_DEVIATION: f64 = 0.25;
pub(crate) const KLIPPER_MIN_JERK: f64 = 5.0;
pub(crate) const OTHER_MIN_JERK: f64 = 10.0;

/// `Plater.cpp:17991`: jerk raised for Klipper is 5, otherwise 10.
pub(crate) fn min_jerk(flavor: GCodeFlavor) -> f64 {
    if flavor == GCodeFlavor::Klipper {
        KLIPPER_MIN_JERK
    } else {
        OTHER_MIN_JERK
    }
}

/// `Plater.cpp:1410-1422`: Marlin 2 with a positive junction deviation.
pub(crate) fn has_junction_deviation(flavor: GCodeFlavor, values: &[crate::OrcaFloat]) -> bool {
    flavor == GCodeFlavor::MarlinFirmware && values.first().is_some_and(|value| value.0 > 0.0)
}

/// `Plater.cpp:16774-16793`: belt counter-rotation is active (X/Y axis with
/// a non-zero angle).
pub(crate) fn belt_calibration_rotation(printer: &crate::PrinterOptions) -> bool {
    if !printer.remaining.belt_printer.0 {
        return false;
    }
    if !matches!(
        printer.remaining.belt_slice_rotation,
        crate::BeltRotationAxis::X | crate::BeltRotationAxis::Y
    ) {
        return false;
    }
    let radians = -printer.remaining.belt_slice_rotation_angle.0 * std::f64::consts::PI / 180.0;
    radians.abs() > EPSILON
}
