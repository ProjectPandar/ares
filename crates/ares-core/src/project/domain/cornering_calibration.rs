//! `Plater::Calib_Cornering` setting writes (`Plater.cpp:18123-18158`).

use super::Project;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{scalar_token, vector_tokens};
use crate::calibration::input_shaping;
use crate::{InputShaperType, SliceError};

impl Project {
    pub(crate) fn apply_cornering_calibration_settings(
        &mut self,
        end: f64,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        let flavor = self.settings.printer.gcode.gcode_flavor;
        let junction = &self
            .settings
            .printer
            .machine
            .machine_max_junction_deviation
            .0;
        if input_shaping::has_junction_deviation(flavor, junction) {
            edits.printer_scalar(
                self,
                "machine_max_junction_deviation",
                vector_tokens("machine_max_junction_deviation", &[end])?,
            );
            let values = &self.settings.process.object.default_junction_deviation.0;
            if values
                .iter()
                .any(|value| matches!(value, crate::Nullable::Value(number) if number.0 != 0.0))
            {
                edits.process_scalar(
                    self,
                    "default_junction_deviation",
                    vector_tokens("default_junction_deviation", &vec![0.0; values.len()])?,
                );
            }
        } else {
            for key in ["machine_max_jerk_x", "machine_max_jerk_y"] {
                edits.printer_scalar(self, key, vector_tokens(key, &[end])?);
            }
            let values = &self.settings.process.object.default_jerk.0;
            if values
                .iter()
                .any(|value| matches!(value, crate::Nullable::Value(number) if number.0 != 0.0))
            {
                edits.process_scalar(
                    self,
                    "default_jerk",
                    vector_tokens("default_jerk", &vec![0.0; values.len()])?,
                );
            }
        }
        self.apply_zero_pressure_advance_where_disabled(&mut edits)?;
        edits.printer_scalar(
            self,
            "resonance_avoidance",
            scalar_token("resonance_avoidance", &false)?,
        );
        edits.printer_scalar(
            self,
            "input_shaping_emit",
            scalar_token("input_shaping_emit", &true)?,
        );
        edits.printer_scalar(
            self,
            "input_shaping_type",
            scalar_token("input_shaping_type", &InputShaperType::Disable)?,
        );
        let flow = self
            .settings
            .filament
            .gcode
            .filament_max_volumetric_speed
            .0
            .first()
            .map_or(0.0, |value| value.0);
        edits.filament_scalar(
            self,
            "filament_max_volumetric_speed",
            vector_tokens("filament_max_volumetric_speed", &[flow.max(200.0)])?,
        );
        self.apply_shared_calibration_settings(&mut edits)?;
        Ok(edits)
    }
}
