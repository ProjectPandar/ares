//! Persistent project-config edits of `Plater::calib_pa` / `_calib_pa_tower`
//! (`Plater.cpp:16903-17249`) and `CalibUtils::update_speed_parameter`.

use super::Project;
use super::calibration::insert_scalar;
use super::calibration_marks::{
    mark_matching_filament_dirty, mark_preset_dirty, matching_filament_slots, printer_dirty_slot,
};
use crate::SliceError;
use crate::options::{
    ExtruderType, FloatOrPercent, NozzleVolumeType, Nullable, OrcaBool, OrcaFloat, OrcaInt,
};
use crate::project::raw_settings::RawConfigValue;

fn parameter_index(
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

fn single_float_token(key: &str, value: &Nullable<OrcaFloat>) -> Result<String, SliceError> {
    let json = match value {
        Nullable::Value(number) => serde_json::json!([number.0]),
        Nullable::Nil => serde_json::json!([null]),
    };
    let typed = serde_json::to_string(&json)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    crate::options::encode_config_value_by_key(key, &typed).map_err(SliceError::InvalidInput)
}

impl Project {
    fn slot_one_filament_speeds(&self) -> (Vec<String>, Vec<f64>) {
        let variants = &self.settings.filament.gcode.filament_extruder_variant.0;
        let speeds = &self.settings.filament.gcode.filament_max_volumetric_speed.0;
        let owners = &self.settings.project.preset.filament_self_index.0;
        if owners.len() == variants.len() {
            let slot: Vec<_> = variants
                .iter()
                .zip(speeds)
                .enumerate()
                .filter(|(index, _)| owners.get(*index).map(|owner| owner.0) == Some(1))
                .map(|(_, pair)| pair)
                .collect();
            if !slot.is_empty() {
                return (
                    slot.iter().map(|(variant, _)| (*variant).clone()).collect(),
                    slot.iter().map(|(_, speed)| speed.0).collect(),
                );
            }
        }
        (
            variants.clone(),
            speeds.iter().map(|speed| speed.0).collect(),
        )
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
}

fn set_slow_down_values(values: &mut Vec<OrcaFloat>, matching: &[usize]) -> bool {
    let changed = matching.iter().any(|&slot| {
        values
            .get(slot)
            .or_else(|| values.first())
            .is_none_or(|value| value.0 != 1.0)
    });
    if values.is_empty() {
        values.push(OrcaFloat(1.0));
        return changed;
    }
    for &slot in matching {
        match values.get_mut(slot) {
            Some(value) => *value = OrcaFloat(1.0),
            None if slot == 0 => values[0] = OrcaFloat(1.0),
            None => {}
        }
    }
    changed
}

fn update_speed_slots(
    target: &mut [Nullable<OrcaFloat>],
    updates: Vec<(usize, f64)>,
    key: &str,
) -> Result<bool, SliceError> {
    let mut changed = false;
    for (index, max_speed) in updates {
        let slot = if let Some(slot) = target.get_mut(index) {
            slot
        } else if let Some(first) = target.first_mut() {
            first
        } else {
            return Err(SliceError::InvalidInput(format!("{key} is empty")));
        };
        if *slot != Nullable::Value(OrcaFloat(max_speed)) {
            changed = true;
            *slot = Nullable::Value(OrcaFloat(max_speed));
        }
    }
    Ok(changed)
}

fn raw_speed_values(target: &[Nullable<OrcaFloat>]) -> Vec<RawConfigValue> {
    target
        .iter()
        .map(|value| {
            RawConfigValue::Text(match value {
                Nullable::Value(number) => number.0.to_string(),
                Nullable::Nil => "nil".to_owned(),
            })
        })
        .collect()
}

impl Project {
    /// `Plater::calib_pa` + `_calib_pa_tower` setting writes
    /// (`Plater.cpp:16903-16940,17200-17249`): printer/filament/process keys
    /// written into the project settings raw map and typed settings.
    pub(crate) fn apply_pressure_advance_calibration_settings(&mut self) -> Result<(), SliceError> {
        super::calibration_marks::strip_empty_metadata_groups(
            &mut self.documents.project_settings_raw,
        );
        self.sync_calibration_filament_colours();
        let resonance_changed = self.settings.printer.machine.resonance_avoidance.0;
        self.settings.printer.machine.resonance_avoidance = OrcaBool(false);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "resonance_avoidance",
            false.into(),
        )?;
        if resonance_changed {
            let slot = printer_dirty_slot(&self.documents.project_settings_raw);
            mark_preset_dirty(
                &mut self.documents.project_settings_raw,
                slot,
                &["resonance_avoidance"],
            )?;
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
            (
                "enable_wrapping_detection",
                self.settings.process.gcode.enable_wrapping_detection.0,
            ),
        ];
        let mut changed_process = Vec::new();
        for (key, old) in process_flags {
            match key {
                "overhang_reverse" => {
                    self.settings.process.region.overhang_reverse = OrcaBool(false)
                }
                "precise_z_height" => {
                    self.settings.process.object.precise_z_height = OrcaBool(false)
                }
                "wipe_inward" => self.settings.process.region.wipe_inward = OrcaBool(false),
                _ => self.settings.process.gcode.enable_wrapping_detection = OrcaBool(false),
            }
            insert_scalar(&mut self.documents.project_settings_raw, key, false.into())?;
            if old {
                changed_process.push(key);
            }
        }
        let slope_changed = self
            .settings
            .process
            .gcode
            .max_volumetric_extrusion_rate_slope
            .0
            != 0.0;
        self.settings
            .process
            .gcode
            .max_volumetric_extrusion_rate_slope = OrcaFloat(0.0);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "max_volumetric_extrusion_rate_slope",
            0.0.into(),
        )?;
        if slope_changed {
            changed_process.push("max_volumetric_extrusion_rate_slope");
        }
        if !changed_process.is_empty() {
            mark_preset_dirty(
                &mut self.documents.project_settings_raw,
                0,
                &changed_process,
            )?;
        }
        let matching = matching_filament_slots(&self.documents.project_settings_raw);
        let slow_down = &mut self.settings.filament.print.slow_down_layer_time.0;
        let slow_down_changed = set_slow_down_values(slow_down, &matching);
        let slow_down_item =
            single_float_token("slow_down_layer_time", &Nullable::Value(OrcaFloat(1.0)))?;
        let existing_slow_down = self
            .documents
            .project_settings_raw
            .get("slow_down_layer_time")
            .and_then(|value| match value {
                RawConfigValue::List(items) => Some(items.clone()),
                _ => None,
            });
        let mut slow_down_raw = existing_slow_down.unwrap_or_default();
        if slow_down_raw.is_empty() {
            slow_down_raw.push(RawConfigValue::Text(slow_down_item.clone()));
        }
        for &slot in &matching {
            if slow_down_raw.len() <= slot {
                let pad = slow_down_raw
                    .first()
                    .cloned()
                    .unwrap_or_else(|| RawConfigValue::Text(slow_down_item.clone()));
                slow_down_raw.resize(slot + 1, pad);
            }
            slow_down_raw[slot] = RawConfigValue::Text(slow_down_item.clone());
        }
        self.documents.project_settings_raw.insert(
            "slow_down_layer_time".to_owned(),
            RawConfigValue::List(slow_down_raw),
        );
        if slow_down_changed {
            mark_matching_filament_dirty(
                &mut self.documents.project_settings_raw,
                &["slow_down_layer_time"],
            )?;
        }
        self.update_speed_parameter("outer_wall_speed")?;
        self.update_speed_parameter("inner_wall_speed")
    }

    fn update_speed_parameter(&mut self, key: &str) -> Result<(), SliceError> {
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
            "outer_wall_speed" => &mut self.settings.process.region.outer_wall_speed.0,
            _ => &mut self.settings.process.region.inner_wall_speed.0,
        };
        if update_speed_slots(target, updates, key)? {
            mark_preset_dirty(&mut self.documents.project_settings_raw, 0, &[key])?;
        }
        let raw_values = raw_speed_values(match key {
            "outer_wall_speed" => &self.settings.process.region.outer_wall_speed.0,
            _ => &self.settings.process.region.inner_wall_speed.0,
        });
        self.documents
            .project_settings_raw
            .insert(key.to_owned(), RawConfigValue::List(raw_values));
        Ok(())
    }

    /// `_calib_apply_belt_mode` print-config write (`Plater.cpp:16808-16812`).
    pub(crate) fn disable_belt_calibration_skirt(&mut self) -> Result<(), SliceError> {
        let changed = self.settings.process.print.skirt_loops.0 != 0;
        self.settings.process.print.skirt_loops = OrcaInt(0);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "skirt_loops",
            0.into(),
        )?;
        if changed {
            mark_preset_dirty(
                &mut self.documents.project_settings_raw,
                0,
                &["skirt_loops"],
            )?;
        }
        Ok(())
    }
}
