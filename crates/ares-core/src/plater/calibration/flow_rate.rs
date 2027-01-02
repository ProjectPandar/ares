//! `Plater::calib_flowrate` preparation (`Plater.cpp:17270-17434`).

use super::super::selection::{self, SelectionKey, SelectionMode};
use crate::calibration::flow_rate;
use crate::{
    CalibrationPresetEdits, FlowRateParams, PlaterSession, ProfileSliceRequest, SliceError,
};

impl PlaterSession {
    /// `Plater::calib_flowrate` with the selected model bytes and presets.
    pub async fn calibrate_flow_rate<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: FlowRateParams,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        if params.pass != 1 && params.pass != 2 {
            return Err(SliceError::InvalidInput(
                "flow rate calibration pass must be 1 or 2".to_owned(),
            ));
        }
        let base = request.request();
        let placed = crate::GuiProfileSliceRequest(ProfileSliceRequest {
            placement: crate::Placement::Center,
            ..base
        });
        let mut session = Self::load_with_profiles(input, placed).await?;
        let edits = session.prepare_flow_rate(params)?;
        session.project.refresh_calibration_settings()?;
        session.finish_pressure_advance_calibration(None)?;
        Ok((session, edits))
    }

    fn prepare_flow_rate(
        &mut self,
        params: FlowRateParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let settings = self.project.settings();
        let nozzle_diameter = settings
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.0, |value| value.0 as f32);
        let layer_height = flow_rate::layer_height(nozzle_diameter);
        let first_layer_height = flow_rate::first_layer_height(
            settings.process.print.initial_layer_print_height.0,
            layer_height,
        );
        let xy_scale = flow_rate::xy_scale(nozzle_diameter);
        let z_scale = flow_rate::z_scale(first_layer_height, layer_height);
        let factor = if xy_scale > 1.2 {
            [f64::from(xy_scale), f64::from(xy_scale), z_scale]
        } else {
            [1.0, 1.0, z_scale]
        };
        let keys: Vec<SelectionKey> = self
            .project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(object, item)| {
                (0..item.volumes().len()).map(move |volume| SelectionKey {
                    object,
                    volume,
                    instance: 0,
                })
            })
            .collect();
        selection::scale_relative(
            &mut self.project,
            SelectionMode::Instance,
            &keys,
            factor,
            crate::plater::SelectionFrame::Prepare,
        )?;
        let mut edits = self.project.apply_flow_rate_calibration_settings(
            params,
            nozzle_diameter,
            layer_height,
            first_layer_height,
        )?;
        edits.merge(self.apply_belt_calibration_mode()?);
        Ok(edits)
    }
}
