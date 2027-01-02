//! Calibration preset edits of `Plater::calib_temp` (`Plater.cpp:17448-17740`).
//! The edits are returned for the browser's preset drafts; the session keeps
//! the model, object options and calibration parameters.

use super::Project;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{scalar_token, vector_tokens};
use crate::project::raw_settings::RawConfigValue;

pub(super) fn matching_filament_slots(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Vec<usize> {
    let Some(value) = raw.get("filament_settings_id") else {
        return vec![0];
    };
    if value.len() == 0 {
        return vec![0];
    }
    let first = value.element(0).and_then(|value| value.token());
    (0..value.len())
        .filter(|&slot| value.element(slot).and_then(|value| value.token()) == first)
        .collect()
}

fn filament_self_indices(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Option<Vec<i32>> {
    let ids = raw.get("filament_self_index")?;
    (0..ids.len())
        .map(|index| {
            ids.element(index)
                .and_then(|value| value.token())
                .and_then(|id| id.parse::<i32>().ok())
        })
        .collect()
}

fn active_slots(
    ids: Option<&[i32]>,
    len: usize,
    filament_count: usize,
    matching: &[bool],
) -> Vec<bool> {
    let owner = |index: usize| -> usize {
        if let Some(ids) = ids {
            if ids.len() == len {
                return usize::try_from(ids[index] - 1).unwrap_or(0);
            }
            if !ids.is_empty() && len.is_multiple_of(ids.len()) {
                let group = len / ids.len();
                return usize::try_from(ids[index / group] - 1).unwrap_or(0);
            }
        }
        if filament_count > 0 && len.is_multiple_of(filament_count) {
            return index / (len / filament_count);
        }
        index.min(matching.len().saturating_sub(1))
    };
    (0..len)
        .map(|index| matching.get(owner(index)).copied().unwrap_or(false))
        .collect()
}

fn active_slot(mask: &[bool], index: usize) -> bool {
    mask.get(index).copied().unwrap_or(false)
}

impl Project {
    pub(crate) fn calibration_printer_name(&self) -> String {
        self.documents
            .project_settings_raw
            .get("printer_settings_id")
            .and_then(|value| value.token())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.settings.project.preset.printer_settings_id.0.clone())
    }

    pub(crate) fn calibration_process_name(&self) -> String {
        self.documents
            .project_settings_raw
            .get("print_settings_id")
            .and_then(|value| value.token())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.settings.project.preset.print_settings_id.0.clone())
    }

    pub(crate) fn calibration_filament_name(&self) -> String {
        self.settings
            .project
            .preset
            .filament_settings_id
            .0
            .first()
            .cloned()
            .or_else(|| {
                self.documents
                    .project_settings_raw
                    .get("filament_settings_id")
                    .and_then(|value| value.element(0))
                    .and_then(|value| value.token())
            })
            .unwrap_or_default()
    }

    fn temperature_mask(&self) -> Vec<bool> {
        let raw = &self.documents.project_settings_raw;
        let ids = filament_self_indices(raw);
        let filament_count = raw
            .get("filament_settings_id")
            .map_or(1, RawConfigValue::len)
            .max(1);
        let raw_printer_variants = raw
            .get("printer_extruder_variant")
            .map_or(1, RawConfigValue::len);
        let printer_variants = self
            .settings
            .printer
            .gcode
            .printer_extruder_variant
            .0
            .len()
            .max(raw_printer_variants)
            .max(1);
        let target_len = filament_count * printer_variants;
        let matching_slots = matching_filament_slots(raw);
        let matching: Vec<bool> = (0..filament_count)
            .map(|slot| matching_slots.contains(&slot))
            .collect();
        active_slots(ids.as_deref(), target_len, filament_count, &matching)
    }

    fn printer_variant_count(&self) -> usize {
        let raw = self
            .documents
            .project_settings_raw
            .get("printer_extruder_variant");
        self.settings
            .printer
            .gcode
            .printer_extruder_variant
            .0
            .len()
            .max(raw.map_or(1, RawConfigValue::len))
            .max(1)
    }

    fn filament_temperatures_differ(&self, start_temp: i32, mask: &[bool]) -> bool {
        let current = [
            &self
                .settings
                .filament
                .print
                .nozzle_temperature_initial_layer
                .0,
            &self.settings.filament.print.nozzle_temperature.0,
        ];
        current.iter().any(|values| {
            values
                .iter()
                .enumerate()
                .any(|(index, value)| active_slot(mask, index) && value.0 != start_temp)
        })
    }

    fn filament_temperature_edits(
        &self,
        start_temp: i32,
        variants: usize,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        let values = vec![start_temp; variants];
        for key in ["nozzle_temperature_initial_layer", "nozzle_temperature"] {
            edits.filament_scalar(self, key, vector_tokens(key, &values)?);
        }
        Ok(edits)
    }

    /// `Plater::calib_temp` upright setting writes (`Plater.cpp:17610-17633`):
    /// printer `resonance_avoidance = false`; every filament temperature slot
    /// set to the start temperature; `enable_wrapping_detection = false`; and
    /// when resizing, `initial_layer_print_height = nozzle / 2`.
    pub(crate) fn apply_temperature_calibration_settings(
        &mut self,
        start_temp: i32,
        nozzle_diameter: f64,
        resize: bool,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        if self.settings.printer.machine.resonance_avoidance.0 {
            edits.printer_scalar(
                self,
                "resonance_avoidance",
                scalar_token("resonance_avoidance", &false)?,
            );
        }
        let mask = self.temperature_mask();
        if self.filament_temperatures_differ(start_temp, &mask) {
            edits.merge(self.filament_temperature_edits(start_temp, self.printer_variant_count())?);
        }
        if self.settings.process.gcode.enable_wrapping_detection.0 {
            edits.process_scalar(
                self,
                "enable_wrapping_detection",
                scalar_token("enable_wrapping_detection", &false)?,
            );
        }
        if resize {
            let height = nozzle_diameter / 2.0;
            if self.settings.process.print.initial_layer_print_height.0 != height {
                edits.process_scalar(
                    self,
                    "initial_layer_print_height",
                    scalar_token("initial_layer_print_height", &height)?,
                );
            }
        }
        Ok(edits)
    }

    /// `_calib_temp_belt_sectioned` (`Plater.cpp:17648-17738`).
    pub(crate) fn apply_belt_sectioned_calibration_settings(
        &mut self,
        start_temp: i32,
        nozzle_diameter: f64,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        if self.settings.printer.machine.resonance_avoidance.0 {
            edits.printer_scalar(
                self,
                "resonance_avoidance",
                scalar_token("resonance_avoidance", &false)?,
            );
        }
        let mask = self.temperature_mask();
        if self.filament_temperatures_differ(start_temp, &mask) {
            edits.merge(self.filament_temperature_edits(start_temp, 1)?);
        }
        if self.settings.process.gcode.enable_wrapping_detection.0 {
            edits.process_scalar(
                self,
                "enable_wrapping_detection",
                scalar_token("enable_wrapping_detection", &false)?,
            );
        }
        let height = nozzle_diameter / 2.0;
        if self.settings.process.print.initial_layer_print_height.0 != height {
            edits.process_scalar(
                self,
                "initial_layer_print_height",
                scalar_token("initial_layer_print_height", &height)?,
            );
        }
        if self.settings.process.print.skirt_loops.0 != 0 {
            edits.process_scalar(self, "skirt_loops", scalar_token("skirt_loops", &0)?);
        }
        Ok(edits)
    }

    /// The belt Overhang branch (`Plater.cpp:17541-17552`).
    pub(crate) fn apply_belt_overhang_calibration_settings(
        &mut self,
        first_temp: i32,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        if self.settings.printer.machine.resonance_avoidance.0 {
            edits.printer_scalar(
                self,
                "resonance_avoidance",
                scalar_token("resonance_avoidance", &false)?,
            );
        }
        let mask = self.temperature_mask();
        if self.filament_temperatures_differ(first_temp, &mask) {
            edits.merge(self.filament_temperature_edits(first_temp, 1)?);
        }
        Ok(edits)
    }

    pub(crate) fn rename_object(&mut self, object: usize, name: &str) {
        self.objects[object].name = name.to_owned();
    }
}
