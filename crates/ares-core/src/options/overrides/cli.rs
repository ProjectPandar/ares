use super::{CliFilamentMaps, ConfigOverrides, OverrideValue, dirty_columns, validate_entry};
use crate::{
    SliceError,
    options::{OrcaInt, OrcaInts, ProjectGCodeSourceOptions},
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

type MapField = fn(&mut ProjectGCodeSourceOptions) -> &mut OrcaInts;

pub(super) fn parse_entries(
    json: &[u8],
) -> Result<std::collections::BTreeMap<String, super::OverrideEntry>, SliceError> {
    serde_json::from_slice(json)
        .map_err(|error| SliceError::InvalidInput(format!("invalid overrides JSON: {error}")))
}

pub(super) fn threshold_error(key: &str, numbers: &[f64]) -> Option<String> {
    if key == "skirt_height" {
        let value = numbers[0];
        return (value < 0.0).then(|| format!("invalid value {}", value as i64));
    }
    let threshold = match key {
        "filament_diameter" => Some(1.0),
        "filament_flow_ratio" => Some(0.0),
        _ => None,
    };
    if let Some(threshold) = threshold {
        if !numbers
            .iter()
            .any(|&value| value < threshold || (threshold == 0.0 && value == 0.0))
        {
            return None;
        }
        return Some(format!(
            "invalid value {}",
            numbers
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    if !matches!(
        key,
        "layer_height"
            | "initial_layer_print_height"
            | "bridge_flow"
            | "internal_bridge_flow"
            | "extruder_clearance_radius"
            | "extruder_clearance_height_to_rod"
            | "extruder_clearance_height_to_lid"
            | "nozzle_height"
    ) {
        return None;
    }
    let value = numbers[0];
    (value <= 0.0 || (key == "layer_height" && (value % 0.000001).abs() > 1e-4))
        .then(|| format!("invalid value {value:.6}"))
}

impl CliFilamentMaps {
    fn provided(&self) -> impl Iterator<Item = (&'static str, &[i32], MapField)> {
        let maps: [(_, _, MapField); 3] = [
            ("filament_map", &self.extruders, |gcode| {
                &mut gcode.filament_map
            }),
            ("filament_nozzle_map", &self.nozzles, |gcode| {
                &mut gcode.filament_nozzle_map
            }),
            ("filament_volume_map", &self.volumes, |gcode| {
                &mut gcode.filament_volume_map
            }),
        ];
        maps.into_iter()
            .filter_map(|(key, values, field)| Some((key, values.as_deref()?, field)))
    }

    pub(crate) fn apply_to_plate(&self, gcode: &mut ProjectGCodeSourceOptions) {
        for (key, values, field) in self.provided() {
            // OrcaSlicer.cpp:6768–6812 replaces -1 only in the slice's extruder map.
            let default = (key == "filament_map")
                .then(|| values.iter().copied().find(|&id| id != -1).unwrap_or(1));
            let normalize = |id| match (id, default) {
                (-1, Some(default)) => default,
                _ => id,
            };
            *field(gcode) = OrcaInts(values.iter().copied().map(normalize).map(OrcaInt).collect());
        }
    }
}

impl ConfigOverrides {
    /// Replaces the filament palette for a coloured OBJ assembly's cluster colours.
    pub(crate) fn with_filament_colour(mut self, colours: &[String]) -> Self {
        self.values.insert(
            "filament_colour".to_owned(),
            OverrideValue {
                tokens: colours.to_vec(),
                cli_numbers: Vec::new(),
                cli_error: None,
            },
        );
        self
    }

    /// Adds the generic registry-driven print options to an existing CLI bag.
    pub fn with_cli_print_overrides(mut self, print: Self) -> Self {
        let marked = print.cli_print_option_keys;
        for key in print.values.keys() {
            if marked.contains(key) {
                self.cli_print_option_keys.insert(key.clone());
            } else {
                self.cli_print_option_keys.remove(key);
            }
        }
        self.printer_technology_state = print
            .printer_technology_state
            .or(self.printer_technology_state);
        self.values.extend(print.values);
        self.cli_print_options |= print.cli_print_options;
        self
    }

    /// Supplies argument provenance for `--slice`; `selected` is false for `--slice 0`.
    pub fn for_cli_filament_maps(selected: bool, maps: CliFilamentMaps) -> Self {
        Self {
            cli_filament_maps: Some((selected, maps)),
            ..Self::empty()
        }
    }

    /// Overlay explicit maps when no slice action derives a plate mapping.
    pub fn for_cli_map_overlay(maps: &CliFilamentMaps) -> Result<Self, SliceError> {
        let mut overrides = Self::empty();
        for (key, values, _) in maps.provided() {
            let tokens = values.iter().map(i32::to_string).collect();
            overrides
                .values
                .insert(key.to_owned(), validate_entry(key, tokens, false)?);
        }
        Ok(overrides)
    }

    /// Decodes the Native CLI's comma-separated physical head types.
    pub fn with_cli_nozzle_volume_type(mut self, wire: String) -> Result<Self, SliceError> {
        let key = "nozzle_volume_type";
        self.values
            .insert(key.to_owned(), validate_entry(key, vec![wire], false)?);
        Ok(self)
    }

    /// Defaults the filament switch flags off, as the Native CLI does at
    /// project load (`OrcaSlicer.cpp:1344-1350`): the flags are live-device
    /// state, so a saved `1` must not reach slicing. A key already present
    /// in the override set was given explicitly and is kept.
    pub fn with_saved_switcher_flags_cleared(mut self) -> Result<Self, SliceError> {
        for key in ["has_filament_switcher", "enable_filament_dynamic_map"] {
            if !self.values.contains_key(key) {
                self.values.insert(
                    key.to_owned(),
                    validate_entry(key, vec!["0".to_owned()], false)?,
                );
            }
        }
        Ok(self)
    }

    /// Applies the overrides onto the raw project-settings view
    /// (`ConfigBase::apply_only`, `Config.cpp:461`: later values win).
    pub(crate) fn apply(&self, raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
        let mut changed = Vec::new();
        let palette = self
            .tokens("filament_colour")
            .map(|colours| raw.overlay_filament_colours(colours))
            .transpose()?
            .flatten();
        for (key, value) in self.raw_entries() {
            if !dirty_columns::same_value(key, raw.get(key), &value)? {
                changed.push(key.as_str());
            }
            raw.insert(key.clone(), value);
        }
        if let Some(palette) = palette {
            raw.insert_strings("filament_colour", &palette);
        }
        dirty_columns::record_changed(raw, &changed)?;
        if let Some(technology) = self.printer_technology_state {
            let token = if technology == 0 { "FFF" } else { "SLA" };
            raw.insert(
                "printer_technology".to_owned(),
                RawConfigValue::Text(token.to_owned()),
            );
        }
        Ok(())
    }
}
