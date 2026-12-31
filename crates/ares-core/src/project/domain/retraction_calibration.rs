//! `Plater::calib_retraction` setting writes (`Plater.cpp:17823-17884`).

use super::Project;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::object_token;
use crate::calibration::edits::scalar_token;
use crate::calibration::retraction;
use crate::{ProcessSeamPosition, ProcessSeamScarfType, ProcessWallSequence};

impl Project {
    /// `Plater.cpp:17834-17870`: printer/process/object writes.
    pub(crate) fn apply_retraction_calibration_settings(
        &mut self,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let nozzle_diameter = self
            .settings
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.0, |value| value.0 as f32);
        let layer_height = retraction::layer_height(nozzle_diameter);
        let layer_height_f64 = f64::from(layer_height);
        let layer_height_token = layer_height_f64.to_string();

        let mut edits = CalibrationPresetEdits::default();
        edits.process_scalar(
            self,
            "enable_wrapping_detection",
            scalar_token("enable_wrapping_detection", &false)?,
        );
        edits.process_scalar(self, "wipe_inward", scalar_token("wipe_inward", &false)?);
        edits.process_scalar(
            self,
            "initial_layer_print_height",
            serde_json::Value::String(layer_height_token.clone()),
        );
        edits.printer_scalar(
            self,
            "resonance_avoidance",
            scalar_token("resonance_avoidance", &false)?,
        );
        edits.printer_scalar(
            self,
            "use_firmware_retraction",
            scalar_token("use_firmware_retraction", &false)?,
        );
        let max_layer_height = &self.settings.project.print.max_layer_height.0;
        if max_layer_height
            .iter()
            .any(|value| value.0 < layer_height_f64)
        {
            let values: Vec<serde_json::Value> = max_layer_height
                .iter()
                .map(|value| serde_json::Value::String(value.0.max(layer_height_f64).to_string()))
                .collect();
            edits.printer_scalar(self, "max_layer_height", serde_json::Value::Array(values));
        }

        let writes = [
            ("wall_loops", object_token("wall_loops", &2_i32)?),
            (
                "top_shell_layers",
                object_token("top_shell_layers", &0_i32)?,
            ),
            (
                "bottom_shell_layers",
                object_token("bottom_shell_layers", &3_i32)?,
            ),
            (
                "sparse_infill_density",
                object_token("sparse_infill_density", &0.0_f64)?,
            ),
            ("layer_height", layer_height_token),
            (
                "alternate_extra_wall",
                object_token("alternate_extra_wall", &false)?,
            ),
            (
                "seam_position",
                object_token("seam_position", &ProcessSeamPosition::Aligned)?,
            ),
            (
                "wall_sequence",
                object_token("wall_sequence", &ProcessWallSequence::InnerOuter)?,
            ),
            (
                "overhang_reverse",
                object_token("overhang_reverse", &false)?,
            ),
            (
                "precise_z_height",
                object_token("precise_z_height", &false)?,
            ),
            (
                "seam_slope_type",
                object_token("seam_slope_type", &ProcessSeamScarfType::None)?,
            ),
        ];
        for (key, value) in writes {
            self.set_object_option(0, key, Some(&value))?;
        }
        Ok(edits)
    }
}
