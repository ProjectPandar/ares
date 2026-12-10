//! `normalize_filament_values_to_variants` (`PrintConfig.cpp:11431-11457`).

use super::{ProjectSettingsRaw, RawConfigValue};
use crate::SliceError;

/// Which upstream self-index regeneration rule a load site ports.
#[derive(Clone, Copy)]
pub(crate) enum SelfIndexRule {
    /// CLI refresh (`OrcaSlicer.cpp:3516-3548`): four range terms.
    Refresh,
    /// 3MF config load (`PresetBundle.cpp:6232-6237`): size only.
    PresetBundleLoad,
}

impl ProjectSettingsRaw {
    /// A per-variant filament option stored once per filament, or once for all of them, is laid
    /// out one value per filament variant of `filament_self_index`.
    pub(crate) fn normalize_filament_values_to_variants(&mut self) {
        let Some(RawConfigValue::List(self_index)) = self.0.get("filament_self_index") else {
            return;
        };
        let Some(ids) = self_index
            .iter()
            .map(|id| id.token()?.parse::<i32>().ok())
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let Some(&filament_count) = ids.iter().max() else {
            return;
        };
        if filament_count <= 0 || filament_count as usize >= ids.len() {
            return;
        }
        let filament_count = filament_count as usize;
        for key in crate::filament_options_with_variant() {
            let Some(RawConfigValue::List(values)) = self.0.get_mut(*key) else {
                continue;
            };
            if values.len() != filament_count && values.len() != 1 {
                continue;
            }
            // `map_variant_indices` (`PrintConfig.cpp:817-831`): a variant takes its filament's
            // value, a single source its only value; an id outside the filaments reads the
            // first value through `get_at`.
            let single = values.len() == 1;
            *values = ids
                .iter()
                .map(|&id| {
                    let index = usize::try_from(id - 1)
                        .ok()
                        .filter(|&index| !single && index < filament_count)
                        .unwrap_or(0);
                    values[index].clone()
                })
                .collect();
        }
    }

    /// `OrcaSlicer.cpp:4250-4259`: the CLI completes the config with the full print config
    /// defaults, then lays the per-variant filament options out again.
    pub(crate) fn complete_filament_variant_defaults(&mut self) -> Result<(), SliceError> {
        for key in crate::filament_options_with_variant() {
            if self.0.contains_key(*key) {
                continue;
            }
            if !crate::option_definition(key)
                .is_some_and(|definition| definition.full_config_default)
            {
                continue;
            }
            // PresetBundle.cpp:508-518 nils nullable filament override defaults.
            let value = crate::profiles::filament_preset_default_value(key)?.ok_or_else(|| {
                SliceError::InvalidInput(format!("missing preset default for {key}"))
            })?;
            self.0.insert((*key).to_owned(), value);
        }
        self.normalize_filament_values_to_variants();
        Ok(())
    }

    /// Applied-config completion at the project load boundary. Non-variant
    /// filament preset vectors the project does not author are sized to the
    /// filament diameter count, extending with their first value or the
    /// option default (`Config.hpp:687-716`). Authored values keep their
    /// stored size: `load_from_json` stores them as authored and the defaults
    /// apply at `OrcaSlicer.cpp:4250-4259` only fills absent keys, while the
    /// CLI `set_at` growth at `:3665-3728` sizes only keys the project lacks.
    /// The `filament_self_index` rule is per call site: see `SelfIndexRule`.
    pub(crate) fn normalize_preset_filament_config(
        &mut self,
        self_index_rule: SelfIndexRule,
    ) -> Result<(), SliceError> {
        let count = self.decoded_vector_len("filament_diameter");
        if count == 0 || self.get("filament_diameter").is_none() {
            return Ok(());
        }
        let authored: std::collections::BTreeSet<String> = self.0.keys().cloned().collect();
        match self_index_rule {
            SelfIndexRule::Refresh => self.resize_refreshed_self_index(count),
            SelfIndexRule::PresetBundleLoad => self.resize_loaded_self_index(count),
        }
        for key in crate::profiles::preset_key_names(crate::ProfileKind::Filament) {
            if matches!(key, "compatible_prints" | "compatible_printers")
                || crate::filament_options_with_variant().contains(&key)
                || crate::profiles::is_filament_dev_key(key)
            {
                continue;
            }
            let Some(definition) = crate::option_definition(key) else {
                continue;
            };
            if !crate::options::json_deserialize::is_vector(definition.kind) {
                continue;
            }
            if authored.contains(key) {
                continue;
            }
            let Some(value) = crate::profiles::filament_preset_default_value(key)? else {
                continue;
            };
            self.resize_preset_vector(key, value, count)?;
        }
        if let Some(RawConfigValue::List(values)) = self.get("filament_settings_id").cloned() {
            let mut values = values;
            values.resize(count, RawConfigValue::Text(String::new()));
            self.insert(
                "filament_settings_id".to_owned(),
                RawConfigValue::List(values),
            );
        }
        self.set_project_filament_dev_options(count, &authored)?;
        if !authored.contains("compatible_process_expression_group") {
            self.insert_strings(
                "compatible_process_expression_group",
                &vec![String::new(); count],
            );
        }
        self.normalize_filament_values_to_variants();
        Ok(())
    }

    /// `set_filament_dev_options` (`PrintConfig.cpp:11430-11443`) at the project
    /// load boundary: development vectors hold one value per filament slot,
    /// taken from the project value or the option default.
    fn set_project_filament_dev_options(
        &mut self,
        count: usize,
        authored: &std::collections::BTreeSet<String>,
    ) -> Result<(), SliceError> {
        for &key in crate::profiles::filament_dev_keys {
            if authored.contains(key) {
                continue;
            }
            let Some(value) = crate::profiles::filament_preset_default_value(key)? else {
                continue;
            };
            self.resize_preset_vector(key, value, count)?;
        }
        Ok(())
    }

    /// `OrcaSlicer.cpp:3516-3548` regenerates an absent or out-of-range
    /// `filament_self_index` at the composed filament count before the
    /// variant mapping at `:3836-3847` rewrites a present one.
    pub(crate) fn resize_refreshed_self_index(&mut self, count: usize) {
        let (max_self_index, min_self_index, present) = self
            .get("filament_self_index")
            .map_or((0, 1, false), self_index_bounds);
        let length = self
            .get("filament_self_index")
            .map_or(0, RawConfigValue::len);
        let count_i64 = count as i64;
        let regenerated = !present
            || max_self_index > count_i64
            || min_self_index < 1
            || max_self_index < count_i64
            || length < count;
        if !regenerated {
            return;
        }
        let indices = (1..=count)
            .map(|index| index.to_string())
            .collect::<Vec<_>>();
        self.insert_strings("filament_self_index", &indices);
    }

    /// `PresetBundle::load_config_file_config` (`PresetBundle.cpp:6230-6237`):
    /// a config loaded over the full defaults has a one-entry index even when
    /// the file has none; regenerate only when its size is below the filament
    /// count, assigning `1..=num_filaments`.
    fn resize_loaded_self_index(&mut self, count: usize) {
        if self.decoded_vector_len("filament_self_index") < count {
            let indices = (1..=count)
                .map(|index| index.to_string())
                .collect::<Vec<_>>();
            self.insert_strings("filament_self_index", &indices);
        }
    }

    fn decoded_vector_len(&self, key: &str) -> usize {
        let Some(value) = self.get(key) else {
            return 0;
        };
        match value {
            RawConfigValue::List(values) => values.len(),
            RawConfigValue::Text(token) => {
                let definition = crate::option_definition(key);
                definition
                    .and_then(|definition| {
                        crate::options::json_deserialize::decode(definition.kind, token).ok()
                    })
                    .map_or(1, |decoded| decoded.len())
            }
            _ => value.len(),
        }
    }

    fn as_preset_vector(
        &self,
        key: &str,
        value: RawConfigValue,
    ) -> Result<Vec<RawConfigValue>, SliceError> {
        match value {
            RawConfigValue::List(values) => Ok(values),
            RawConfigValue::Text(token) => {
                let definition = crate::option_definition(key).ok_or_else(|| {
                    SliceError::InvalidInput(format!("missing option definition for {key}"))
                })?;
                let decoded = crate::options::json_deserialize::decode(definition.kind, &token)
                    .map_err(SliceError::InvalidInput)?;
                Ok(match decoded {
                    RawConfigValue::List(values) => values,
                    other => vec![other],
                })
            }
            other => Ok(vec![other]),
        }
    }

    fn resize_preset_vector(
        &mut self,
        key: &str,
        value: RawConfigValue,
        count: usize,
    ) -> Result<(), SliceError> {
        let mut values = self.as_preset_vector(key, value)?;
        let fill = match values.first() {
            Some(first) => first.clone(),
            None => match crate::profiles::filament_preset_default_value(key)? {
                Some(RawConfigValue::List(defaults)) => defaults
                    .into_iter()
                    .next()
                    .unwrap_or(RawConfigValue::Text(String::new())),
                _ => RawConfigValue::Text(String::new()),
            },
        };
        values.resize(count, fill);
        self.insert(key.to_owned(), RawConfigValue::List(values));
        Ok(())
    }
}

fn self_index_bounds(value: &RawConfigValue) -> (i64, i64, bool) {
    let parsed = (0..value.len()).map(|index| {
        value
            .element(index)
            .and_then(RawConfigValue::token)
            .and_then(|token| token.parse::<i64>().ok())
    });
    let mut max_self_index = 0_i64;
    let mut min_self_index = 1_i64;
    let mut present = true;
    for slot in parsed {
        match slot {
            Some(slot) => {
                max_self_index = max_self_index.max(slot);
                min_self_index = min_self_index.min(slot);
            }
            None => present = false,
        }
    }
    (max_self_index, min_self_index, present)
}
