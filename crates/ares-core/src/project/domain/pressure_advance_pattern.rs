//! `Plater::_calib_pa_pattern` setting writes (`Plater.cpp:16942-17045`).

use super::Project;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{scalar_token, vector_tokens};
use crate::options::{
    GCodeFlavor, Nullable, OrcaFloatsNullable, ProcessBrimType, ProcessPrintSequence,
};
use crate::project::raw_settings::RawConfigValue;

fn float_or_percent_token(key: &str, value: f64) -> Result<serde_json::Value, SliceError> {
    let typed = serde_json::json!({"value": value, "percent": false}).to_string();
    crate::options::encode_config_value_by_key(key, &typed)
        .map(serde_json::Value::String)
        .map_err(SliceError::InvalidInput)
}

fn nullable_at(values: &OrcaFloatsNullable, index: usize) -> f64 {
    match values.0.get(index).or_else(|| values.0.first()) {
        Some(Nullable::Value(value)) => value.0,
        _ => 0.0,
    }
}

fn vector_len(project: &Project, key: &str) -> usize {
    project
        .documents
        .project_settings_raw
        .get(key)
        .map_or(1, RawConfigValue::len)
        .max(1)
}

fn has_junction_deviation(settings: &crate::options::ProjectSettings) -> bool {
    settings.printer.gcode.gcode_flavor == GCodeFlavor::MarlinFirmware
        && settings
            .printer
            .machine
            .machine_max_junction_deviation
            .0
            .first()
            .is_some_and(|value| value.0 > 0.0)
}

impl Project {
    /// `_calib_pa_pattern` setting writes (`Plater.cpp:16942-17045`).
    pub(crate) fn apply_pressure_advance_pattern_settings(
        &mut self,
        params: &crate::CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = self.apply_pressure_advance_common_settings()?;
        let extruder_id = params.extruder_id.max(0) as usize;
        for key in ["filament_retract_when_changing_layer", "filament_wipe"] {
            let len = match key {
                "filament_retract_when_changing_layer" => self
                    .settings
                    .filament
                    .retract_overrides
                    .filament_retract_when_changing_layer
                    .len(),
                _ => self.settings.filament.retract_overrides.filament_wipe.len(),
            };
            if len > 0 {
                let values = vec![false; len];
                edits.filament_scalar(self, key, vector_tokens(key, &values)?);
            }
        }
        let extruder_count = vector_len(self, "wipe");
        for key in ["wipe", "retract_when_changing_layer"] {
            let len = vector_len(self, key).max(extruder_count);
            edits.printer_scalar(self, key, vector_tokens(key, &vec![false; len])?);
        }
        let mut accel = nullable_at(
            &self.settings.process.object.outer_wall_acceleration,
            extruder_id,
        );
        if accel == 0.0 {
            accel = nullable_at(
                &self.settings.process.object.inner_wall_acceleration,
                extruder_id,
            );
        }
        if accel == 0.0 {
            accel = nullable_at(
                &self.settings.process.object.default_acceleration,
                extruder_id,
            );
        }
        if !params.accelerations.is_empty() {
            accel = params
                .accelerations
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
        }
        let len = vector_len(self, "outer_wall_acceleration");
        edits.process_scalar(
            self,
            "outer_wall_acceleration",
            vector_tokens("outer_wall_acceleration", &vec![accel; len])?,
        );
        edits.process_scalar(
            self,
            "print_sequence",
            scalar_token("print_sequence", &ProcessPrintSequence::ByLayer)?,
        );
        if !has_junction_deviation(&self.settings)
            && nullable_at(&self.settings.process.object.default_jerk, extruder_id) > 0.0
        {
            let mut jerk = nullable_at(&self.settings.process.object.outer_wall_jerk, extruder_id);
            if jerk == 0.0 {
                jerk = nullable_at(&self.settings.process.object.inner_wall_jerk, extruder_id);
            }
            if jerk == 0.0 {
                jerk = nullable_at(&self.settings.process.object.default_jerk, extruder_id);
            }
            for key in [
                "default_jerk",
                "outer_wall_jerk",
                "inner_wall_jerk",
                "top_surface_jerk",
                "infill_jerk",
                "travel_jerk",
            ] {
                let len = vector_len(self, key);
                edits.process_scalar(self, key, vector_tokens(key, &vec![jerk; len])?);
            }
        }
        if has_junction_deviation(&self.settings) {
            let len = vector_len(self, "default_junction_deviation");
            edits.process_scalar(
                self,
                "default_junction_deviation",
                vector_tokens("default_junction_deviation", &vec![0.0; len])?,
            );
        }
        let nozzle = self
            .settings
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.4, |value| value.0);
        let initial_speed_len = vector_len(self, "initial_layer_speed");
        edits.process_scalar(
            self,
            "initial_layer_speed",
            vector_tokens("initial_layer_speed", &vec![30.0; initial_speed_len])?,
        );
        edits.process_scalar(
            self,
            "line_width",
            float_or_percent_token("line_width", nozzle * 112.5 / 100.0)?,
        );
        edits.process_scalar(
            self,
            "initial_layer_line_width",
            float_or_percent_token("initial_layer_line_width", nozzle * 140.0 / 100.0)?,
        );
        edits.process_scalar(self, "skirt_loops", scalar_token("skirt_loops", &0_i32)?);
        edits.process_scalar(self, "wall_loops", scalar_token("wall_loops", &3_i32)?);
        edits.process_scalar(
            self,
            "brim_type",
            scalar_token("brim_type", &ProcessBrimType::NoBrim)?,
        );
        edits.process_scalar(
            self,
            "enable_wrapping_detection",
            scalar_token("enable_wrapping_detection", &false)?,
        );
        let speeds = &params.speeds;
        let outer_speed = if speeds.is_empty() {
            let line_width = nozzle * 112.5 / 100.0;
            let layer_height = self.settings.process.object.layer_height.0;
            let max_volumetric = self
                .settings
                .filament
                .gcode
                .filament_max_volumetric_speed
                .0
                .first()
                .map_or(0.0, |value| value.0);
            let speed = crate::calibration::pa_line::find_optimal_pa_speed(
                line_width,
                layer_height,
                nozzle,
                max_volumetric,
                Some(nullable_at(
                    &self.settings.process.region.outer_wall_speed,
                    extruder_id,
                )),
            );
            Some(speed)
        } else if speeds.len() == 1 {
            Some(speeds[0])
        } else {
            None
        };
        if let Some(speed) = outer_speed {
            let len = vector_len(self, "outer_wall_speed");
            edits.process_scalar(
                self,
                "outer_wall_speed",
                vector_tokens("outer_wall_speed", &vec![speed; len])?,
            );
        }
        Ok(edits)
    }
}
