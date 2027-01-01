//! `Plater::calib_VFA` preparation (`Plater.cpp:17886-17968`).

use super::super::selection;
use crate::calibration::vfa;
use crate::{
    CalibMode, CalibParams, CalibrationPresetEdits, PlaterSession, ProfileSliceRequest, SliceError,
};

impl PlaterSession {
    /// `Plater::calib_VFA` with the caller's selected presets.
    pub async fn calibrate_vfa<'a>(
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
            CalibMode::VfaTower => session.prepare_vfa(params)?,
            _ => return Ok((session, CalibrationPresetEdits::default())),
        };
        session.project.refresh_calibration_settings()?;
        session.refresh_calibration_input();
        Ok((session, edits))
    }

    fn prepare_vfa(&mut self, params: CalibParams) -> Result<CalibrationPresetEdits, SliceError> {
        self.project.fold_calibration_volume_translation();
        let nozzle = vfa::nozzle_diameter(
            &self.project.settings().project.print.nozzle_diameter.0,
            params.extruder_id,
        );
        let layer_height = vfa::layer_height(params.vfa_layer_height, nozzle);
        let height = vfa::cut_height(params.start, params.end, params.step);
        let (min, max) = selection::instance_bounding_box(&self.project, (0, 0));
        if height < max[2] - min[2] {
            super::cut_calibration(self, (0, 0), height, [false, true])?;
        }
        if params.nozzle_based_resize {
            let (xy, z) = vfa::scale(nozzle, layer_height);
            if (xy - 1.0).abs() > crate::calibration::EPSILON
                || (z - 1.0).abs() > crate::calibration::EPSILON
            {
                self.project.scale_calibration_volume(0, [xy, xy, z]);
            }
        }
        self.project.ensure_objects_on_bed(&[0]);
        let mut edits = self
            .project
            .apply_vfa_calibration_settings(&params, layer_height)?;
        edits.merge(self.apply_belt_calibration_mode()?);
        let mut calib_params = params;
        calib_params.vfa_layer_height = if calib_params.nozzle_based_resize {
            layer_height
        } else {
            0.0
        };
        self.finish_pressure_advance_calibration(Some(calib_params))?;
        Ok(edits)
    }
}
