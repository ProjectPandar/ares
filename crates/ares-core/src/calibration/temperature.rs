//! Source-cited constants and geometry cuts of `Plater::calib_temp`
//! (`Plater.cpp:17448-17740`). Shared by the upright and belt preparations.

use crate::OrcaFloat;

/// `base_temp_tower_nozzle_diameter` (`Plater.cpp:17449`).
pub(crate) const BASE_NOZZLE_DIAMETER: f64 = 0.4;
/// `base_temp_tower_block_height` (`Plater.cpp:17450`).
pub(crate) const BASE_BLOCK_HEIGHT: f64 = 10.0;
/// `base_temp_tower_temp_step` (`Plater.cpp:17451`).
pub(crate) const TEMPERATURE_STEP: i32 = 5;
/// `libslic3r.h:52` `EPSILON`.
pub(crate) const EPSILON: f64 = 1e-4;

/// The dialog's start temperature (`lround(params.start)`).
pub(crate) fn rounded_temperature(value: f64) -> i32 {
    value.round() as i32
}

/// `Plater.cpp:17569-17580`: the selected extruder's nozzle diameter with
/// the 0.4 mm reference fallback.
pub(crate) fn nozzle_diameter(values: &[OrcaFloat], extruder_id: i32) -> f64 {
    let index = usize::try_from(extruder_id.max(0)).unwrap_or(usize::MAX);
    let Some(value) = values
        .get(index)
        .or_else(|| values.last())
        .map(|value| value.0)
    else {
        return BASE_NOZZLE_DIAMETER;
    };
    if value <= 0.0 {
        BASE_NOZZLE_DIAMETER
    } else {
        value
    }
}

/// Upright tower block cuts (`Plater.cpp:17583-17602`): upper height
/// `(500 - end) / 5 + 1` blocks with the flat-surface epsilon subtracted;
/// lower height `(500 - start) / 5` blocks with the epsilon added. `None`
/// means the block count is zero (no cut); the height check happens in the
/// plater before cutting.
pub(crate) fn upright_cut_heights(start: f64, end: f64) -> (Option<f64>, Option<f64>) {
    let upper_blocks = ((500.0 - end) / f64::from(TEMPERATURE_STEP) + 1.0).round() as i64;
    let upper = (upper_blocks > 0).then_some(upper_blocks as f64 * BASE_BLOCK_HEIGHT - EPSILON);
    let lower_blocks = ((500.0 - start) / f64::from(TEMPERATURE_STEP)).round() as i64;
    let lower = (lower_blocks > 0).then_some(lower_blocks as f64 * BASE_BLOCK_HEIGHT + EPSILON);
    (upper, lower)
}
