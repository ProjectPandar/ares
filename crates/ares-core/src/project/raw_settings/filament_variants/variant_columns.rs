//! v2.5.5 `ensure_filament_variant_columns` (`PrintConfig.cpp:11467-11480`).

use super::super::{ProjectSettingsRaw, RawConfigValue};

fn parse_self_index(value: &RawConfigValue) -> Option<Vec<i64>> {
    match value {
        RawConfigValue::List(items) => items
            .iter()
            .map(|value| value.token()?.parse::<i64>().ok())
            .collect(),
        RawConfigValue::Text(token) => token
            .split(',')
            .map(|value| value.trim().parse::<i64>().ok())
            .collect(),
        _ => None,
    }
}

impl ProjectSettingsRaw {
    pub(crate) fn ensure_filament_variant_columns(&mut self, filament_count: usize) {
        let Some(columns) = self.get("filament_self_index").and_then(parse_self_index) else {
            return;
        };
        if columns.len() != filament_count {
            return;
        }
        if !columns
            .iter()
            .enumerate()
            .all(|(index, value)| *value == index as i64 + 1)
        {
            return;
        }
        let standard = RawConfigValue::Text("Direct Drive Standard".to_owned());
        match self.get_mut("filament_extruder_variant") {
            Some(RawConfigValue::List(variants)) => {
                if variants.len() < filament_count {
                    variants.resize(filament_count, standard);
                }
            }
            Some(RawConfigValue::Text(text)) if text.is_empty() => {
                self.insert(
                    "filament_extruder_variant".to_owned(),
                    RawConfigValue::List(vec![standard; filament_count]),
                );
            }
            None => {
                self.insert(
                    "filament_extruder_variant".to_owned(),
                    RawConfigValue::List(vec![standard; filament_count]),
                );
            }
            Some(_) => {}
        }
    }

    /// `OrcaSlicer.cpp:4304-4311`: fill the per-filament variant columns
    /// against the embedded filament count when the CLI selection has none.
    pub(crate) fn fill_embedded_variant_columns(&mut self, selected_count: usize) {
        let count = selected_count.max(self.decoded_vector_len("filament_diameter"));
        if count > 0 {
            self.ensure_filament_variant_columns(count);
        }
    }
}
