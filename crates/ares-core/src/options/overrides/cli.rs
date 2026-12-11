use super::{CliFilamentMaps, ConfigOverrides, validate_entry};
use crate::{
    SliceError,
    options::{OrcaInt, OrcaInts, ProjectGCodeSourceOptions},
};

type MapField = fn(&mut ProjectGCodeSourceOptions) -> &mut OrcaInts;

pub(super) fn parse_entries(
    json: &[u8],
) -> Result<std::collections::BTreeMap<String, super::OverrideEntry>, SliceError> {
    serde_json::from_slice(json)
        .map_err(|error| SliceError::InvalidInput(format!("invalid overrides JSON: {error}")))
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
    /// Adds the generic registry-driven print options to an existing CLI bag.
    pub fn with_cli_print_overrides(mut self, print: Self) -> Self {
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
}
