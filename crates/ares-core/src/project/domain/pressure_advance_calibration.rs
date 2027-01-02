//! Calibration preset edits of `Plater::calib_pa` / `_calib_pa_tower`
//! (`Plater.cpp:16903-17249`) and `CalibUtils::update_speed_parameter`.

use super::Project;
use super::calibration::matching_filament_slots;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{scalar_token, vector_tokens};
use crate::options::{
    ExtruderType, FloatOrPercent, NozzleVolumeType, Nullable, OrcaFloat, OrcaInt,
};
use crate::project::raw_settings::RawConfigValue;

pub(super) fn parameter_index(
    settings: &crate::options::ProjectSettings,
    key: &str,
    extruder_index: i32,
    extruder_type: ExtruderType,
    nozzle_volume_type: NozzleVolumeType,
) -> usize {
    use crate::options::registry::{
        filament_options_with_variant, print_options_with_variant, printer_options_with_variant_1,
        printer_options_with_variant_2,
    };
    let (id_name, variant_name, stride) = if printer_options_with_variant_1().contains(&key) {
        (Some("printer_extruder_id"), "printer_extruder_variant", 1)
    } else if printer_options_with_variant_2().contains(&key) {
        (Some("printer_extruder_id"), "printer_extruder_variant", 2)
    } else if filament_options_with_variant().contains(&key) {
        (None, "filament_extruder_variant", 1)
    } else if print_options_with_variant().contains(&key) {
        (Some("print_extruder_id"), "print_extruder_variant", 1)
    } else {
        return 0;
    };
    let ids: Option<&[OrcaInt]> = match id_name {
        Some("printer_extruder_id") => Some(&settings.printer.gcode.printer_extruder_id.0),
        Some("print_extruder_id") => Some(&settings.process.region.print_extruder_id.0),
        _ => None,
    };
    let variants: &[String] = match variant_name {
        "printer_extruder_variant" => &settings.printer.gcode.printer_extruder_variant.0,
        "filament_extruder_variant" => &settings.filament.gcode.filament_extruder_variant.0,
        _ => &settings.process.region.print_extruder_variant.0,
    };
    let groups = &settings.printer.remaining.extruder_variant_list.0;
    let variant = crate::options::canonical_variant(extruder_type, nozzle_volume_type);
    crate::options::get_index_for_extruder(
        (extruder_index + 1, &variant),
        ids,
        variants,
        groups,
        stride,
    )
    .unwrap_or(0)
}

impl Project {
    pub(super) fn slot_one_filament_values(&self) -> (Vec<String>, Vec<f64>, Vec<f64>) {
        let variants = &self.settings.filament.gcode.filament_extruder_variant.0;
        let speeds = &self.settings.filament.gcode.filament_max_volumetric_speed.0;
        let ratios = &self.settings.filament.gcode.filament_flow_ratio;
        let owners = &self.settings.project.preset.filament_self_index.0;
        let ratio_at = |index: usize| match ratios.get(index).or_else(|| ratios.first()) {
            Some(Nullable::Value(value)) => value.0,
            Some(Nullable::Nil) => f64::NAN,
            None => f64::NAN,
        };
        if owners.len() == variants.len() {
            let slot: Vec<_> = variants
                .iter()
                .zip(speeds)
                .enumerate()
                .filter(|(index, _)| owners.get(*index).map(|owner| owner.0) == Some(1))
                .collect();
            if !slot.is_empty() {
                return (
                    slot.iter()
                        .map(|(_, (variant, _))| (*variant).clone())
                        .collect(),
                    slot.iter().map(|(_, (_, speed))| speed.0).collect(),
                    slot.iter().map(|(index, _)| ratio_at(*index)).collect(),
                );
            }
        }
        (
            variants.clone(),
            speeds.iter().map(|speed| speed.0).collect(),
            (0..variants.len()).map(ratio_at).collect(),
        )
    }

    fn slot_one_filament_speeds(&self) -> (Vec<String>, Vec<f64>) {
        let (variants, speeds, _) = self.slot_one_filament_values();
        (variants, speeds)
    }

    fn speed_updates(
        &self,
        key: &str,
        extruder_nums: usize,
        flow_volume: f64,
    ) -> Vec<(usize, f64)> {
        let extruder_types = &self.settings.printer.gcode.extruder_type.0;
        let volume_types = &self.settings.project.gcode.nozzle_volume_type.0;
        let (filament_variants, filament_speeds) = self.slot_one_filament_speeds();
        let groups = &self.settings.printer.remaining.extruder_variant_list.0;
        let mut updates = Vec::with_capacity(extruder_nums);
        for index in 0..extruder_nums {
            let extruder_type = extruder_types.get(index).copied().unwrap_or_default();
            let volume_type = volume_types.get(index).copied().unwrap_or_default();
            let variant = crate::options::canonical_variant(extruder_type, volume_type);
            let filament_index = crate::options::get_index_for_extruder(
                (index as i32 + 1, &variant),
                None,
                &filament_variants,
                groups,
                1,
            )
            .unwrap_or(0);
            let max_volumetric_speed = filament_speeds
                .get(filament_index)
                .or_else(|| filament_speeds.first())
                .copied()
                .unwrap_or(0.0);
            let max_speed = max_volumetric_speed / flow_volume;
            let index = parameter_index(
                &self.settings,
                key,
                index as i32,
                extruder_type,
                volume_type,
            );
            updates.push((index, max_speed));
        }
        updates
    }

    fn slow_down_edit(
        &self,
        matching: &[usize],
    ) -> Result<Option<CalibrationPresetEdits>, SliceError> {
        let values = &self.settings.filament.print.slow_down_layer_time.0;
        let changed = matching.iter().any(|&slot| {
            values
                .get(slot)
                .or_else(|| values.first())
                .is_none_or(|value| value.0 != 1.0)
        });
        if !changed {
            return Ok(None);
        }
        let filament_count = self
            .documents
            .project_settings_raw
            .get("filament_settings_id")
            .map_or(1, RawConfigValue::len)
            .max(1);
        let raw_len = self
            .documents
            .project_settings_raw
            .get("slow_down_layer_time")
            .map_or(1, RawConfigValue::len);
        let variants = if raw_len.is_multiple_of(filament_count) {
            (raw_len / filament_count).max(1)
        } else {
            1
        };
        let mut edits = CalibrationPresetEdits::default();
        edits.filament_scalar(
            self,
            "slow_down_layer_time",
            vector_tokens("slow_down_layer_time", &vec![1.0; variants])?,
        );
        Ok(Some(edits))
    }

    /// The shared `Plater::calib_pa` writes (`Plater.cpp:16917-16924`).
    pub(crate) fn apply_pressure_advance_common_settings(
        &mut self,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        if self.settings.printer.machine.resonance_avoidance.0 {
            edits.printer_scalar(
                self,
                "resonance_avoidance",
                scalar_token("resonance_avoidance", &false)?,
            );
        }
        let process_flags = [
            (
                "overhang_reverse",
                self.settings.process.region.overhang_reverse.0,
            ),
            (
                "precise_z_height",
                self.settings.process.object.precise_z_height.0,
            ),
            ("wipe_inward", self.settings.process.region.wipe_inward.0),
        ];
        for (key, old) in process_flags {
            if old {
                edits.process_scalar(self, key, scalar_token(key, &false)?);
            }
        }
        Ok(edits)
    }

    /// `Plater::calib_pa` + `_calib_pa_tower` setting writes
    /// (`Plater.cpp:16903-16940,17200-17249`).
    pub(crate) fn apply_pressure_advance_calibration_settings(
        &mut self,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = self.apply_pressure_advance_common_settings()?;
        if self.settings.process.gcode.enable_wrapping_detection.0 {
            edits.process_scalar(
                self,
                "enable_wrapping_detection",
                scalar_token("enable_wrapping_detection", &false)?,
            );
        }
        if self
            .settings
            .process
            .gcode
            .max_volumetric_extrusion_rate_slope
            .0
            != 0.0
        {
            edits.process_scalar(
                self,
                "max_volumetric_extrusion_rate_slope",
                scalar_token("max_volumetric_extrusion_rate_slope", &0.0)?,
            );
        }
        let matching = matching_filament_slots(&self.documents.project_settings_raw);
        if let Some(slow_down) = self.slow_down_edit(&matching)? {
            edits.merge(slow_down);
        }
        if let Some(value) = self.update_speed_parameter("outer_wall_speed")? {
            edits.process_scalar(self, "outer_wall_speed", value);
        }
        if let Some(value) = self.update_speed_parameter("inner_wall_speed")? {
            edits.process_scalar(self, "inner_wall_speed", value);
        }
        Ok(edits)
    }

    fn update_speed_parameter(&self, key: &str) -> Result<Option<serde_json::Value>, SliceError> {
        let extruder_nums = self.settings.project.print.nozzle_diameter.0.len().max(1);
        let nozzle_diameter = self
            .settings
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.0, |value| value.0) as f32;
        let layer_height = self.settings.process.object.layer_height.0 as f32;
        let mut line_width = match self.settings.process.object.line_width {
            FloatOrPercent::Float(value) => value,
            FloatOrPercent::Percent(percent) => f64::from(nozzle_diameter) * percent.0 / 100.0,
        } as f32;
        if line_width <= 0.0 {
            line_width = 1.125_f32 * nozzle_diameter;
        }
        let flow_volume = crate::project_slice::calibration_flow_volume(
            f64::from(line_width),
            f64::from(layer_height),
        )?;
        let updates = self.speed_updates(key, extruder_nums, flow_volume);
        let target = match key {
            "outer_wall_speed" => &self.settings.process.region.outer_wall_speed.0,
            _ => &self.settings.process.region.inner_wall_speed.0,
        };
        let mut values = target.clone();
        let mut changed = false;
        for (index, max_speed) in updates {
            let slot = if let Some(slot) = values.get_mut(index) {
                slot
            } else if let Some(first) = values.first_mut() {
                first
            } else {
                return Err(SliceError::InvalidInput(format!("{key} is empty")));
            };
            if *slot != Nullable::Value(OrcaFloat(max_speed)) {
                changed = true;
                *slot = Nullable::Value(OrcaFloat(max_speed));
            }
        }
        if !changed {
            return Ok(None);
        }
        let tokens: Vec<serde_json::Value> = values
            .iter()
            .map(|value| {
                serde_json::Value::String(match value {
                    Nullable::Value(number) => number.0.to_string(),
                    Nullable::Nil => "nil".to_owned(),
                })
            })
            .collect();
        Ok(Some(serde_json::Value::Array(tokens)))
    }

    /// `_calib_apply_belt_mode` print-config write (`Plater.cpp:16808-16812`).
    pub(crate) fn disable_belt_calibration_skirt(
        &self,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let mut edits = CalibrationPresetEdits::default();
        if self.settings.process.print.skirt_loops.0 != 0 {
            edits.process_scalar(self, "skirt_loops", scalar_token("skirt_loops", &0)?);
        }
        Ok(edits)
    }
}

impl Project {
    /// A copy of the prepared project with calibration preset edits applied
    /// as raw settings overrides, used to generate the pattern custom G-code
    /// with the same configuration the following slice will see.
    pub(crate) fn project_with_calibration_edits(
        &self,
        edits: &CalibrationPresetEdits,
    ) -> Result<Project, SliceError> {
        let mut map = serde_json::Map::new();
        for edit in [&edits.printer, &edits.process, &edits.filament]
            .into_iter()
            .flatten()
        {
            for (key, value) in &edit.values {
                map.insert(key.clone(), value.clone());
            }
        }
        if map.is_empty() {
            return Ok(self.clone());
        }
        let json = serde_json::to_vec(&serde_json::Value::Object(map))
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        let overrides = crate::ConfigOverrides::from_json(&json)?;
        let mut project = self.clone();
        let raw = project.documents.project_settings_raw.clone();
        project.apply_project_config(raw, &overrides, false)?;
        Ok(project)
    }

    pub(crate) fn calibration_is_bbl(&self) -> Result<bool, SliceError> {
        crate::print::validate::project_is_bbl(
            &self.settings,
            &self.documents.project_settings_raw,
            None,
        )
    }
}
