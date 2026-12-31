//! `Plater::calib_retraction` preparation (`Plater.cpp:17823-17884`).

use super::super::selection;
use crate::calibration::retraction;
use crate::{
    CalibMode, CalibParams, CalibrationPresetEdits, CutPlacement, CutPlacementChoice,
    PlaterSession, ProfileSliceRequest, SliceError,
};

impl PlaterSession {
    /// `Plater::calib_retraction` with the caller's selected presets.
    pub async fn calibrate_retraction<'a>(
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
        let edits = match params.mode {
            CalibMode::RetractionTower => session.prepare_retraction(params)?,
            _ => return Ok((session, CalibrationPresetEdits::default())),
        };
        session.project.refresh_calibration_settings()?;
        session.refresh_calibration_input();
        Ok((session, edits))
    }

    fn prepare_retraction(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        self.project.fold_calibration_volume_translation();
        let mut edits = self.project.apply_retraction_calibration_settings()?;
        let height = retraction::cut_height(params.start, params.end, params.step);
        let placement = CutPlacement {
            upper: CutPlacementChoice::KeepOrientation,
            lower: CutPlacementChoice::KeepOrientation,
        };
        let (min, max) = selection::instance_bounding_box(&self.project, (0, 0));
        if height < max[2] - min[2] {
            self.cut_with_placement((0, 0), height, [false, true], placement)?;
        }
        edits.merge(self.apply_belt_calibration_mode()?);
        self.finish_pressure_advance_calibration(Some(params))?;
        Ok(edits)
    }
}
