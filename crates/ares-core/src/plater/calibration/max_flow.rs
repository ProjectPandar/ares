//! `Plater::calib_max_vol_speed` preparation (`Plater.cpp:17741-17821`).

use super::super::selection;
use crate::calibration::max_flow;
use crate::options::{Nullable, OrcaFloat};
use crate::{
    CalibMode, CalibParams, CalibrationPresetEdits, CutPlacement, CutPlacementChoice,
    PlaterSession, ProfileSliceRequest, SliceError,
};

fn first_flow_ratio(values: &[Nullable<OrcaFloat>]) -> f64 {
    match values.first() {
        Some(Nullable::Value(value)) => value.0,
        Some(Nullable::Nil) | None => f64::NAN,
    }
}

impl PlaterSession {
    /// `Plater::calib_max_vol_speed` with the caller's selected presets.
    pub async fn calibrate_max_flow<'a>(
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
            CalibMode::VolSpeedTower => session.prepare_max_flow(params)?,
            _ => return Ok((session, CalibrationPresetEdits::default())),
        };
        session.project.refresh_calibration_settings()?;
        session.refresh_calibration_input();
        Ok((session, edits))
    }

    fn prepare_max_flow(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        self.project.fold_calibration_volume_translation();
        let (bed_width, object_width) = {
            let settings = self.project.settings();
            let area = &settings.printer.remaining.printable_area.0;
            let bed_width = area
                .iter()
                .map(|point| point.x)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), x| {
                    (min.min(x), max.max(x))
                });
            let (min, max) = selection::instance_bounding_box(&self.project, (0, 0));
            (bed_width.1 - bed_width.0, max[0] - min[0])
        };
        let scale = (bed_width - 10.0) / object_width;
        if scale < 1.0 {
            self.project.scale_calibration_volume(0, [scale, 1.0, 1.0]);
        }
        let (line_width, layer_height, flow_ratio) = {
            let settings = self.project.settings();
            let nozzle_diameter = settings
                .project
                .print
                .nozzle_diameter
                .0
                .first()
                .map_or(0.0, |value| value.0);
            (
                max_flow::line_width(nozzle_diameter),
                max_flow::layer_height(nozzle_diameter),
                first_flow_ratio(&settings.filament.gcode.filament_flow_ratio),
            )
        };
        let mut edits = self.project.apply_max_flow_calibration_settings()?;
        let height = max_flow::cut_height(params.start, params.end, params.step);
        let placement = CutPlacement {
            upper: CutPlacementChoice::KeepOrientation,
            lower: CutPlacementChoice::KeepOrientation,
        };
        let (min, max) = selection::instance_bounding_box(&self.project, (0, 0));
        if height < max[2] - min[2] {
            self.cut_with_placement((0, 0), height, [false, true], placement)?;
        }
        edits.merge(self.apply_belt_calibration_mode()?);
        let mm3_per_mm = max_flow::speed_scale(line_width, layer_height, flow_ratio)?;
        let mut new_params = params;
        new_params.start /= mm3_per_mm;
        new_params.end /= mm3_per_mm;
        new_params.step /= mm3_per_mm;
        self.finish_pressure_advance_calibration(Some(new_params))?;
        Ok(edits)
    }
}
