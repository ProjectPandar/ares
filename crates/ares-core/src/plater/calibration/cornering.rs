//! `Plater::Calib_Cornering` preparation (`Plater.cpp:18105-18168`).

use crate::calibration::CalibrationPresetEdits;
use crate::calibration::input_shaping;
use crate::{CalibMode, CalibParams, PlaterSession, ProfileSliceRequest, SliceError};

impl PlaterSession {
    /// `Plater::Calib_Cornering` (`Plater.cpp:18105-18168`).
    pub async fn calibrate_cornering<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: CalibParams,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        let base = request.request();
        let placed = crate::GuiProfileSliceRequest(ProfileSliceRequest {
            placement: crate::Placement::Center,
            ..base
        });
        let mut session = Self::load_with_profiles(input, placed).await?;
        if params.mode != CalibMode::Cornering {
            return Ok((session, CalibrationPresetEdits::default()));
        }
        let edits = session.prepare_cornering(params)?;
        session.project.refresh_calibration_settings()?;
        session.refresh_calibration_input();
        Ok((session, edits))
    }

    fn prepare_cornering(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        self.project.fold_calibration_volume_translation();
        if params.test_model == 0
            && input_shaping::belt_calibration_rotation(&self.project.settings().printer)
        {
            self.project
                .rotate_calibration_object(0, [0.0, 0.0, std::f64::consts::PI]);
        }
        let mut edits = self
            .project
            .apply_cornering_calibration_settings(params.end)?;
        edits.merge(self.apply_belt_calibration_mode()?);
        self.finish_pressure_advance_calibration(Some(params))?;
        Ok(edits)
    }
}
