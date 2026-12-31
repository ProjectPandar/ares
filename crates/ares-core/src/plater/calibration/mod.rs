//! Calibration preparation (`Plater::calib_*`).

mod flow_rate;
mod max_flow;
mod pa;
mod pa_pattern;
mod retraction;
mod temperature;

use crate::SliceError;

pub(super) fn option_token<T: serde::Serialize>(
    key: &str,
    value: &T,
) -> Result<String, SliceError> {
    crate::calibration::edits::object_token(key, value)
}
