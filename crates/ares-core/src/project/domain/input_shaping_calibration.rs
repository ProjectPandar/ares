//! `Plater::calib_input_shaping_freq` / `calib_input_shaping_damp` setting
//! writes (`Plater.cpp:17987-18036`, `:18038-18103`).

use super::Project;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{object_token, scalar_token, vector_tokens};
use crate::calibration::input_shaping;
use crate::{CalibParams, ProcessBrimType, ProcessInfillPattern, ProcessTimelapseType, SliceError};

impl Project {
    pub(crate) fn apply_input_shaping_calibration_settings(
        &mut self,
        params: &CalibParams,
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
        edits.filament_scalar(
            self,
            "slow_down_layer_time",
            vector_tokens("slow_down_layer_time", &[0.0_f64])?,
        );
        edits.filament_scalar(
            self,
            "slow_down_min_speed",
            vector_tokens("slow_down_min_speed", &[0.0_f64])?,
        );
        edits.filament_scalar(
            self,
            "slow_down_for_layer_cooling",
            vector_tokens("slow_down_for_layer_cooling", &[false])?,
        );
        if !damping {
            edits.process_scalar(
                self,
                "layer_height",
                scalar_token("layer_height", &0.2_f64)?,
            );
        }
        let overhang_len = self.settings.process.region.enable_overhang_speed.0.len();
        if overhang_len > 0 {
            edits.process_scalar(
                self,
                "enable_overhang_speed",
                vector_tokens("enable_overhang_speed", &vec![false; overhang_len])?,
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
        edits.process_scalar(
            self,
            "timelapse_type",
            scalar_token("timelapse_type", &ProcessTimelapseType::Traditional)?,
        );
        edits.process_scalar(self, "wall_loops", scalar_token("wall_loops", &1_i32)?);
        edits.process_scalar(
            self,
            "top_shell_layers",
            scalar_token("top_shell_layers", &0_i32)?,
        );
        edits.process_scalar(
            self,
            "bottom_shell_layers",
            scalar_token("bottom_shell_layers", &1_i32)?,
        );
        edits.process_scalar(
            self,
            "sparse_infill_density",
            scalar_token("sparse_infill_density", &0.0_f64)?,
        );
        edits.process_scalar(
            self,
            "detect_thin_wall",
            scalar_token("detect_thin_wall", &false)?,
        );
        edits.process_scalar(self, "spiral_mode", scalar_token("spiral_mode", &true)?);
        edits.process_scalar(
            self,
            "spiral_mode_smooth",
            scalar_token("spiral_mode_smooth", &false)?,
        );
        edits.process_scalar(
            self,
            "bottom_surface_pattern",
            scalar_token("bottom_surface_pattern", &ProcessInfillPattern::Rectilinear)?,
        );
        let machine = &self.settings.printer.machine;
        let max_speed = machine
            .machine_max_speed_x
            .0
            .first()
            .map_or(0.0, |value| value.0)
            .min(
                machine
                    .machine_max_speed_y
                    .0
                    .first()
                    .map_or(0.0, |value| value.0),
            );
        let max_accel = machine
            .machine_max_acceleration_extruding
            .0
            .first()
            .map_or(0.0, |value| value.0);
        let speed_len = self.settings.process.region.outer_wall_speed.0.len();
        edits.process_scalar(
            self,
            "outer_wall_speed",
            vector_tokens("outer_wall_speed", &vec![max_speed; speed_len])?,
        );
        for key in ["default_acceleration", "outer_wall_acceleration"] {
            let len = match key {
                "default_acceleration" => self.settings.process.object.default_acceleration.0.len(),
                _ => self.settings.process.object.outer_wall_acceleration.0.len(),
            };
            edits.process_scalar(self, key, vector_tokens(key, &vec![max_accel; len])?);
        }
        edits.process_scalar(
            self,
            "precise_z_height",
            scalar_token("precise_z_height", &false)?,
        );
        for (key, token) in [
            (
                "brim_type",
                object_token("brim_type", &ProcessBrimType::OuterOnly)?,
            ),
            ("brim_width", object_token("brim_width", &3.0_f64)?),
            (
                "brim_object_gap",
                object_token("brim_object_gap", &0.0_f64)?,
            ),
        ] {
            self.set_object_option(0, key, Some(&token))?;
        }
        let _ = params;
        Ok(edits)
    }

    fn apply_zero_pressure_advance_where_disabled(
        &self,
        edits: &mut CalibrationPresetEdits,
    ) -> Result<(), SliceError> {
        let enable = &self.settings.filament.gcode.enable_pressure_advance.0;
        let pa = &self.settings.filament.gcode.pressure_advance.0;
        let adaptive = &self.settings.filament.gcode.adaptive_pressure_advance.0;
        if enable.is_empty() || pa.is_empty() || adaptive.is_empty() {
            return Ok(());
        }
        let count = enable.len().max(pa.len()).max(adaptive.len());
        let mut next_enable = enable.clone();
        let mut next_pa = pa.clone();
        let mut next_adaptive = adaptive.clone();
        next_enable.resize(count, crate::OrcaBool(true));
        next_pa.resize(count, crate::OrcaFloat(0.0));
        next_adaptive.resize(count, crate::OrcaBool(false));
        let mut changed = next_enable.len() != enable.len()
            || next_pa.len() != pa.len()
            || next_adaptive.len() != adaptive.len();
        for index in 0..count {
            if !next_enable[index].0 {
                next_enable[index] = crate::OrcaBool(true);
                next_pa[index] = crate::OrcaFloat(0.0);
                next_adaptive[index] = crate::OrcaBool(false);
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        let enable_values: Vec<bool> = next_enable.iter().map(|value| value.0).collect();
        let pa_values: Vec<f64> = next_pa.iter().map(|value| value.0).collect();
        let adaptive_values: Vec<bool> = next_adaptive.iter().map(|value| value.0).collect();
        edits.filament_scalar(
            self,
            "enable_pressure_advance",
            vector_tokens("enable_pressure_advance", &enable_values)?,
        );
        edits.filament_scalar(
            self,
            "pressure_advance",
            vector_tokens("pressure_advance", &pa_values)?,
        );
        edits.filament_scalar(
            self,
            "adaptive_pressure_advance",
            vector_tokens("adaptive_pressure_advance", &adaptive_values)?,
        );
        Ok(())
    }
}
