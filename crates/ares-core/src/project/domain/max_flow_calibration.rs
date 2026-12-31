//! `Plater::calib_max_vol_speed` setting writes (`Plater.cpp:17741-17821`).

use super::Project;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{object_token, scalar_token, vector_tokens};
use crate::calibration::max_flow;
use crate::{ProcessBrimType, ProcessTimelapseType};

impl Project {
    /// `Plater.cpp:17763-17796`: object, filament, printer and process writes.
    pub(crate) fn apply_max_flow_calibration_settings(
        &mut self,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let nozzle_diameter = self
            .settings
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.0, |value| value.0);
        let line_width = max_flow::line_width(nozzle_diameter);
        let layer_height = max_flow::layer_height(nozzle_diameter);
        let line_width_token = line_width.to_string();
        let layer_height_token = layer_height.to_string();

        let mut edits = CalibrationPresetEdits::default();
        let filament_speeds = &self.settings.filament.gcode.filament_max_volumetric_speed.0;
        if !filament_speeds.is_empty() {
            let raised = filament_speeds
                .first()
                .map_or(0.0, |value| value.0)
                .max(max_flow::MIN_FILAMENT_MAX_VOLUMETRIC_SPEED);
            let values = vec![serde_json::Value::String(raised.to_string()); filament_speeds.len()];
            edits.filament_scalar(
                self,
                "filament_max_volumetric_speed",
                serde_json::Value::Array(values),
            );
        }
        edits.filament_scalar(
            self,
            "slow_down_layer_time",
            vector_tokens("slow_down_layer_time", &[0.0_f64])?,
        );
        let max_layer_height = &self.settings.project.print.max_layer_height.0;
        if max_layer_height.iter().any(|value| value.0 < layer_height) {
            let values: Vec<serde_json::Value> = max_layer_height
                .iter()
                .map(|value| serde_json::Value::String(value.0.max(layer_height).to_string()))
                .collect();
            edits.printer_scalar(self, "max_layer_height", serde_json::Value::Array(values));
        }
        edits.printer_scalar(
            self,
            "resonance_avoidance",
            scalar_token("resonance_avoidance", &false)?,
        );
        edits.process_scalar(
            self,
            "timelapse_type",
            scalar_token("timelapse_type", &ProcessTimelapseType::Traditional)?,
        );
        edits.process_scalar(self, "spiral_mode", scalar_token("spiral_mode", &true)?);
        edits.process_scalar(
            self,
            "spiral_starting_flow_ratio",
            scalar_token("spiral_starting_flow_ratio", &1.0_f64)?,
        );
        edits.process_scalar(
            self,
            "max_volumetric_extrusion_rate_slope",
            scalar_token("max_volumetric_extrusion_rate_slope", &0.0_f64)?,
        );
        edits.process_scalar(
            self,
            "enable_wrapping_detection",
            scalar_token("enable_wrapping_detection", &false)?,
        );

        let writes = [
            (
                "enable_overhang_speed",
                object_token("enable_overhang_speed", &vec![false])?,
            ),
            ("wall_loops", object_token("wall_loops", &1_i32)?),
            (
                "alternate_extra_wall",
                object_token("alternate_extra_wall", &false)?,
            ),
            (
                "top_shell_layers",
                object_token("top_shell_layers", &0_i32)?,
            ),
            (
                "bottom_shell_layers",
                object_token("bottom_shell_layers", &0_i32)?,
            ),
            (
                "sparse_infill_density",
                object_token("sparse_infill_density", &0.0_f64)?,
            ),
            ("outer_wall_line_width", line_width_token),
            ("layer_height", layer_height_token),
            (
                "brim_type",
                object_token("brim_type", &ProcessBrimType::OuterAndInner)?,
            ),
            ("brim_width", object_token("brim_width", &5.0_f64)?),
            (
                "brim_object_gap",
                object_token("brim_object_gap", &0.0_f64)?,
            ),
            (
                "precise_z_height",
                object_token("precise_z_height", &false)?,
            ),
        ];
        for (key, value) in writes {
            self.set_object_option(0, key, Some(&value))?;
        }
        Ok(edits)
    }
}
