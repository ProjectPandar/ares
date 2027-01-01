//! `Plater::calib_input_shaping_freq` / `calib_input_shaping_damp`
//! preparation (`Plater.cpp:17970-18103`).

use crate::calibration::CalibrationPresetEdits;
use crate::calibration::input_shaping;
use crate::{CalibMode, CalibParams, PlaterSession, ProfileSliceRequest, SliceError};

impl PlaterSession {
    pub async fn calibrate_input_shaping_freq<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: CalibParams,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        Self::calibrate_input_shaping(input, request, params, CalibMode::InputShapingFreq, false)
            .await
    }

    pub async fn calibrate_input_shaping_damp<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: CalibParams,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        Self::calibrate_input_shaping(input, request, params, CalibMode::InputShapingDamp, true)
            .await
    }

    async fn calibrate_input_shaping<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: CalibParams,
        mode: CalibMode,
        damping: bool,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        let base = request.request();
        let placed = crate::GuiProfileSliceRequest(ProfileSliceRequest {
            placement: crate::Placement::Center,
            ..base
        });
        let mut session = Self::load_with_profiles(input, placed).await?;
        let prepare = params.mode == mode;
        let edits = if prepare {
            session.prepare_input_shaping(params, damping)?
        } else {
            CalibrationPresetEdits::default()
        };
        if prepare {
            session.project.refresh_calibration_settings()?;
            session.refresh_calibration_input();
        }
        Ok((session, edits))
    }

    fn prepare_input_shaping(
        &mut self,
        params: CalibParams,
        damping: bool,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        self.project.fold_calibration_volume_translation();
        if params.test_model < 1
            && input_shaping::belt_calibration_rotation(&self.project.settings().printer)
        {
            self.project
                .rotate_calibration_object(0, [0.0, 0.0, std::f64::consts::PI]);
        }
        let mut edits = self
            .project
            .apply_input_shaping_calibration_settings(&params, damping)?;
        edits.merge(self.apply_belt_calibration_mode()?);
        self.finish_pressure_advance_calibration(Some(params))?;
        Ok(edits)
    }
}
