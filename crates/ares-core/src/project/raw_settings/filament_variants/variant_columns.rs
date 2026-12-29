//! v2.5.5 `ensure_filament_variant_columns` (`PrintConfig.cpp:11467-11480`).

use super::super::{ProjectSettingsRaw, RawConfigValue};

impl ProjectSettingsRaw {
    pub(crate) fn ensure_filament_variant_columns(&mut self, filament_count: usize) {
        let columns: Vec<i64> = match self.get("filament_self_index") {
            Some(RawConfigValue::List(items)) => {
                let mut parsed = Vec::with_capacity(items.len());
                for value in items {
                    let Some(value) = value.token().and_then(|token| token.parse::<i64>().ok())
                    else {
                        return;
                    };
                    parsed.push(value);
                }
                parsed
            }
            Some(RawConfigValue::Text(token)) => {
                let mut parsed = Vec::new();
                for value in token.split(',').map(str::trim) {
                    let Ok(value) = value.parse::<i64>() else {
                        return;
                    };
                    parsed.push(value);
                }
                parsed
            }
            _ => return,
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
