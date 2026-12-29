//! Persistent project-config edits of `Plater::calib_temp`
//! (`Plater.cpp:17448-17647`): printer/filament/process keys written into
//! the project settings raw map so they survive save, not slice overrides.

use super::Project;
use super::calibration_marks::{
    mark_matching_filament_dirty, mark_preset_dirty, matching_filament_slots, printer_dirty_slot,
};
use crate::SliceError;
use crate::options::{OrcaBool, OrcaFloat, OrcaInt, OrcaInts};
use crate::project::raw_settings::RawConfigValue;

fn scalar_token(key: &str, value: serde_json::Value) -> Result<String, SliceError> {
    crate::options::encode_config_value_by_key(key, &value.to_string())
        .map_err(SliceError::InvalidInput)
}

fn filament_self_indices(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Option<Vec<i32>> {
    let ids = raw.get("filament_self_index")?;
    (0..ids.len())
        .map(|index| {
            ids.element(index)
                .and_then(RawConfigValue::token)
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

fn active_slot(mask: Option<&[bool]>, index: usize) -> bool {
    mask.is_none_or(|mask| mask.get(index).copied().unwrap_or(false))
}

fn expand_values(source: &[OrcaInt], target_len: usize, filament_count: usize) -> Vec<OrcaInt> {
    if source.len() == target_len {
        return source.to_vec();
    }
    if source.len().is_multiple_of(filament_count) && target_len.is_multiple_of(filament_count) {
        let old_width = source.len() / filament_count;
        let new_width = target_len / filament_count;
        return source
            .chunks(old_width)
            .flat_map(|chunk| {
                (0..new_width)
                    .map(|index| chunk[index.min(old_width - 1)])
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    let mut source = source.to_vec();
    source.resize(target_len, source[0]);
    source
}

fn expand_raw_items(
    items: Vec<RawConfigValue>,
    target_len: usize,
    filament_count: usize,
) -> Vec<RawConfigValue> {
    if items.len() == target_len {
        return items;
    }
    if items.len().is_multiple_of(filament_count) && target_len.is_multiple_of(filament_count) {
        let old_width = items.len() / filament_count;
        let new_width = target_len / filament_count;
        return items
            .chunks(old_width)
            .flat_map(|chunk| {
                (0..new_width)
                    .map(|index| chunk[index.min(old_width - 1)].clone())
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    let mut items = items;
    items.resize(target_len, RawConfigValue::Text(String::new()));
    items
}

fn temperature_slots(
    project: &mut Project,
    key: &str,
    start_temp: i32,
    (target_len, filament_count): (usize, usize),
    mask: Option<&[bool]>,
) -> Result<bool, SliceError> {
    let values = match key {
        "nozzle_temperature_initial_layer" => {
            &mut project
                .settings
                .filament
                .print
                .nozzle_temperature_initial_layer
                .0
        }
        _ => &mut project.settings.filament.print.nozzle_temperature.0,
    };
    let existing = project
        .documents
        .project_settings_raw
        .get(key)
        .and_then(|value| match value {
            RawConfigValue::List(items) => Some(items.clone()),
            _ => None,
        });
    let expanded = expand_values(values, target_len, filament_count);
    values.clear();
    values.extend(expanded.iter().enumerate().map(|(index, value)| {
        if active_slot(mask, index) {
            OrcaInt(start_temp)
        } else {
            *value
        }
    }));
    let existing_items = existing.unwrap_or_else(|| {
        values
            .iter()
            .map(|value| RawConfigValue::Text(value.0.to_string()))
            .collect()
    });
    let rendered = expand_raw_items(existing_items, target_len, filament_count)
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            if active_slot(mask, index) {
                RawConfigValue::Text(start_temp.to_string())
            } else {
                item
            }
        })
        .collect();
    project
        .documents
        .project_settings_raw
        .insert(key.to_owned(), RawConfigValue::List(rendered));
    Ok(expanded
        .iter()
        .enumerate()
        .any(|(index, value)| active_slot(mask, index) && value.0 != start_temp))
}

impl Project {
    /// `Plater::calib_temp` upright setting writes (`Plater.cpp:17610-17633`):
    /// printer `resonance_avoidance = false`; every filament temperature slot
    /// set to the start temperature; `enable_wrapping_detection = false`; and
    /// when resizing, `initial_layer_print_height = nozzle / 2`.
    pub(crate) fn apply_temperature_calibration_settings(
        &mut self,
        start_temp: i32,
        nozzle_diameter: f64,
        resize: bool,
    ) -> Result<(), SliceError> {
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

        let ids = filament_self_indices(&self.documents.project_settings_raw);
        let filament_count = self
            .documents
            .project_settings_raw
            .get("filament_settings_id")
            .map_or(1, RawConfigValue::len)
            .max(1);
        let raw_printer_variants = self
            .documents
            .project_settings_raw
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
        let matching_slots = matching_filament_slots(&self.documents.project_settings_raw);
        let matching_mask: Vec<bool> = (0..filament_count)
            .map(|slot| matching_slots.contains(&slot))
            .collect();
        let mask = active_slots(ids.as_deref(), target_len, filament_count, &matching_mask);
        for key in ["nozzle_temperature_initial_layer", "nozzle_temperature"] {
            if temperature_slots(
                self,
                key,
                start_temp,
                (target_len, filament_count),
                Some(mask.as_slice()),
            )? {
                mark_matching_filament_dirty(
                    &mut self.documents.project_settings_raw,
                    &["nozzle_temperature", "nozzle_temperature_initial_layer"],
                )?;
            }
        }

        let wrapping_changed = self.settings.process.gcode.enable_wrapping_detection.0;
        self.settings.process.gcode.enable_wrapping_detection = OrcaBool(false);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "enable_wrapping_detection",
            false.into(),
        )?;
        if wrapping_changed {
            mark_preset_dirty(
                &mut self.documents.project_settings_raw,
                0,
                &["enable_wrapping_detection"],
            )?;
        }
        if resize {
            let height = nozzle_diameter / 2.0;
            let height_changed = self.settings.process.print.initial_layer_print_height.0 != height;
            self.settings.process.print.initial_layer_print_height = OrcaFloat(height);
            insert_scalar(
                &mut self.documents.project_settings_raw,
                "initial_layer_print_height",
                serde_json::json!(height),
            )?;
            if height_changed {
                mark_preset_dirty(
                    &mut self.documents.project_settings_raw,
                    0,
                    &["initial_layer_print_height"],
                )?;
            }
        }
        Ok(())
    }
}

impl Project {
    fn set_single_filament_temperature(&mut self, temperature: i32) -> Result<(), SliceError> {
        let values = OrcaInts(vec![OrcaInt(temperature)]);
        self.settings
            .filament
            .print
            .nozzle_temperature_initial_layer = values.clone();
        self.settings.filament.print.nozzle_temperature = values;
        for key in ["nozzle_temperature_initial_layer", "nozzle_temperature"] {
            self.documents.project_settings_raw.insert(
                key.to_owned(),
                RawConfigValue::List(vec![RawConfigValue::Text(temperature.to_string())]),
            );
        }
        mark_matching_filament_dirty(
            &mut self.documents.project_settings_raw,
            &["nozzle_temperature", "nozzle_temperature_initial_layer"],
        )
    }

    /// `_calib_temp_belt_sectioned` (`Plater.cpp:17648-17738`): printer/filament/process
    /// settings of the belt Standard temperature tower.
    pub(crate) fn apply_belt_sectioned_calibration_settings(
        &mut self,
        start_temp: i32,
        nozzle_diameter: f64,
    ) -> Result<(), SliceError> {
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
        self.set_single_filament_temperature(start_temp)?;
        let wrapping_changed = self.settings.process.gcode.enable_wrapping_detection.0;
        self.settings.process.gcode.enable_wrapping_detection = OrcaBool(false);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "enable_wrapping_detection",
            false.into(),
        )?;
        let height = nozzle_diameter / 2.0;
        let height_changed = self.settings.process.print.initial_layer_print_height.0 != height;
        self.settings.process.print.initial_layer_print_height = OrcaFloat(height);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "initial_layer_print_height",
            serde_json::json!(height),
        )?;
        let skirt_changed = self.settings.process.print.skirt_loops.0 != 0;
        self.settings.process.print.skirt_loops = OrcaInt(0);
        insert_scalar(
            &mut self.documents.project_settings_raw,
            "skirt_loops",
            0.into(),
        )?;
        let mut keys = Vec::new();
        if wrapping_changed {
            keys.push("enable_wrapping_detection");
        }
        if height_changed {
            keys.push("initial_layer_print_height");
        }
        if skirt_changed {
            keys.push("skirt_loops");
        }
        if !keys.is_empty() {
            mark_preset_dirty(&mut self.documents.project_settings_raw, 0, &keys)?;
        }
        Ok(())
    }

    /// The belt Overhang branch (`Plater.cpp:17541-17552`): filament temperatures reset to
    /// a one-value vector holding the first temperature, printer resonance avoidance off.
    pub(crate) fn apply_belt_overhang_calibration_settings(
        &mut self,
        first_temp: i32,
    ) -> Result<(), SliceError> {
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
        self.set_single_filament_temperature(first_temp)?;
        Ok(())
    }

    pub(crate) fn rename_object(&mut self, object: usize, name: &str) {
        self.objects[object].name = name.to_owned();
    }
}

pub(super) fn insert_scalar(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    key: &str,
    value: serde_json::Value,
) -> Result<(), SliceError> {
    let token = scalar_token(key, value)?;
    raw.insert(key.to_owned(), RawConfigValue::Text(token));
    Ok(())
}
