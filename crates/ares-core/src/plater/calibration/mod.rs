//! Calibration preparation (`Plater::calib_*`).

mod flow_rate;
mod pa;
mod pa_pattern;
mod temperature;

use crate::SliceError;

pub(super) fn option_token<T: serde::Serialize>(
    key: &str,
    value: &T,
) -> Result<String, SliceError> {
    let typed = serde_json::to_string(value)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    crate::options::encode_config_value_by_key(key, &typed).map_err(SliceError::InvalidInput)
}
