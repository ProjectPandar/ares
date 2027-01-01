//! `Plater::calib_input_shaping_freq` / `calib_input_shaping_damp` setting
//! writes (`Plater.cpp:17987-18036`, `:18038-18103`).

use super::Project;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{scalar_token, vector_tokens};
use crate::calibration::input_shaping;

impl Project {
    pub(crate) fn apply_input_shaping_calibration_settings(
        &mut self,
        damping: bool,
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
            let value = junction
                .first()
                .map_or(input_shaping::MIN_JUNCTION_DEVIATION, |value| {
                    value.0.max(input_shaping::MIN_JUNCTION_DEVIATION)
                });
            edits.printer_scalar(
                self,
                "machine_max_junction_deviation",
                vector_tokens("machine_max_junction_deviation", &[value])?,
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
            let jerk = input_shaping::min_jerk(flavor);
            for (key, values) in [
                (
                    "machine_max_jerk_x",
                    &self.settings.printer.machine.machine_max_jerk_x.0,
                ),
                (
                    "machine_max_jerk_y",
                    &self.settings.printer.machine.machine_max_jerk_y.0,
                ),
            ] {
                let value = values.first().map_or(jerk, |value| value.0.max(jerk));
                edits.printer_scalar(self, key, vector_tokens(key, &[value])?);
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
            scalar_token("input_shaping_emit", &false)?,
        );
        if !damping {
            edits.process_scalar(
                self,
                "layer_height",
                scalar_token("layer_height", &0.2_f64)?,
            );
        }
        edits.process_scalar(
            self,
            "accel_to_decel_enable",
            scalar_token("accel_to_decel_enable", &true)?,
        );
        edits.process_scalar(
            self,
            "accel_to_decel_factor",
            scalar_token("accel_to_decel_factor", &100.0_f64)?,
        );
        self.apply_shared_calibration_settings(&mut edits)?;
        Ok(edits)
    }
}
