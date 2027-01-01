//! `Plater::calib_VFA` setting writes (`Plater.cpp:17935-17954`).

use super::Project;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{object_token, scalar_token, vector_tokens};
use crate::{CalibParams, ProcessBrimType, ProcessTimelapseType, SliceError};

impl Project {
    /// `Plater.cpp:17935-17954`: printer, filament, process and object writes.
    pub(crate) fn apply_vfa_calibration_settings(
        &mut self,
        params: &CalibParams,
        layer_height: f64,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        edits.printer_scalar(
            self,
            "resonance_avoidance",
            scalar_token("resonance_avoidance", &false)?,
        );
        edits.filament_scalar(
            self,
            "slow_down_layer_time",
            vector_tokens("slow_down_layer_time", &[0.0_f64])?,
        );
        let overhang = &self.settings.process.region.enable_overhang_speed.0;
        if !overhang.is_empty() {
            let values = vec![false; overhang.len()];
            edits.process_scalar(
                self,
                "enable_overhang_speed",
                vector_tokens("enable_overhang_speed", &values)?,
            );
        }
        edits.process_scalar(
            self,
            "timelapse_type",
            scalar_token("timelapse_type", &ProcessTimelapseType::Traditional)?,
        );
        edits.process_scalar(self, "wall_loops", scalar_token("wall_loops", &1_i32)?);
        edits.process_scalar(
            self,
            "alternate_extra_wall",
            scalar_token("alternate_extra_wall", &false)?,
        );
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
            "enable_wrapping_detection",
            scalar_token("enable_wrapping_detection", &false)?,
        );
        edits.process_scalar(
            self,
            "precise_z_height",
            scalar_token("precise_z_height", &false)?,
        );
        if params.nozzle_based_resize {
            edits.process_scalar(
                self,
                "initial_layer_print_height",
                serde_json::Value::String(layer_height.to_string()),
            );
            self.set_object_option(0, "layer_height", Some(&layer_height.to_string()))?;
        }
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
        Ok(edits)
    }
}
