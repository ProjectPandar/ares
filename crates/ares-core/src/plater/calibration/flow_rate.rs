//! `Plater::calib_flowrate` preparation (`Plater.cpp:17270-17434`).

use crate::{CalibrationPresetEdits, FlowRateParams, PlaterSession, SliceError};

impl PlaterSession {
    pub async fn calibrate_flow_rate<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: FlowRateParams,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        let _ = (input, request, params);
        Err(SliceError::InvalidInput(
            "flow rate calibration is not implemented".to_owned(),
        ))
    }
}
