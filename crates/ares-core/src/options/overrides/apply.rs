//! Writing the overrides into the raw project settings.
use super::{ConfigOverrides, dirty_columns, is_scalar};
use crate::{
    SliceError,
    options::registry::option_definition,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

const FILAMENT_COLOUR: &str = "filament_colour";

impl ConfigOverrides {
    /// Collects the validated override tokens as a raw config map.
    pub(crate) fn raw_map(&self) -> std::collections::BTreeMap<String, RawConfigValue> {
        self.raw_entries()
            .map(|(key, value)| (key.clone(), value))
            .collect()
    }

    /// Builds a validated override set from a raw config map. Raw lists already
    /// hold per-element tokens, so they bypass the single-token wire decode of
    /// [`Self::from_json`] (which would split a one-element string token).
    pub(crate) fn from_raw_map(
        map: std::collections::BTreeMap<String, RawConfigValue>,
    ) -> Result<Self, SliceError> {
        fn raw_token(value: &RawConfigValue) -> Option<String> {
            match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                RawConfigValue::Number(number) => Some(number.to_string()),
                RawConfigValue::Flag(flag) => Some(u8::from(*flag).to_string()),
                RawConfigValue::Null => Some("nil".to_owned()),
                RawConfigValue::List(_) | RawConfigValue::Object(_) => None,
            }
        }
        fn raw_list_value(
            key: &str,
            items: &[RawConfigValue],
        ) -> Result<super::OverrideValue, SliceError> {
            let tokens = items
                .iter()
                .map(raw_token)
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| super::invalid(key, "list contains a non-single value"))?;
            let Some(definition) = option_definition(key) else {
                let reason = if crate::options::typed_legacy::transform_obsolete(key).is_some() {
                    "obsolete Orca option key"
                } else {
                    "unknown Orca option key"
                };
                return Err(super::invalid(key, reason));
            };
            if is_scalar(definition.kind) {
                return super::validate_entry(key, tokens, false);
            }
            let decoded = super::WireValue::Sequence(tokens);
            let cli_numbers = super::validate_numeric_range(key, definition.kind, &decoded)?;
            crate::options::model_config_deserialize::validate_decoded_model_config_value(
                key, &decoded,
            )?;
            let tokens = match decoded {
                super::WireValue::Scalar(value) => vec![value],
                super::WireValue::Sequence(values) => values,
            };
            Ok(super::OverrideValue {
                tokens,
                cli_numbers,
                cli_error: None,
            })
        }
        let mut values = std::collections::BTreeMap::new();
        for (key, value) in map {
            let override_value = match &value {
                RawConfigValue::List(items) => raw_list_value(&key, items)?,
                other => {
                    let Some(token) = raw_token(other) else {
                        return Err(super::invalid(&key, "list contains a non-single value"));
                    };
                    super::validate_entry(&key, vec![token], false)?
                }
            };
            values.insert(key, override_value);
        }
        Ok(Self {
            values,
            ..Self::empty()
        })
    }

    /// Applies another validated override set on top of this one.
    pub fn with_overrides(&self, overrides: &Self) -> Result<Self, SliceError> {
        let mut map = self.raw_map();
        map.extend(overrides.raw_map());
        Self::from_raw_map(map)
    }

    /// Settings-shaped JSON object (`Metadata/project_settings.config`).
    pub fn to_settings_json(&self) -> serde_json::Value {
        serde_json::to_value(self.raw_map()).unwrap_or(serde_json::Value::Null)
    }

    /// The values written over the settings as they are. The command line's
    /// `filament_colour` is not one of them: `OrcaSlicer.cpp:3871-3873` takes it
    /// out of `m_extra_config`, and [`Self::apply`] merges it.
    pub(crate) fn raw_entries(&self) -> impl Iterator<Item = (&String, RawConfigValue)> {
        self.values
            .iter()
            .filter(|(key, _)| {
                *key != FILAMENT_COLOUR || !self.cli_print_option_keys.contains(*key)
            })
            .map(|(key, override_value)| {
                let tokens = &override_value.tokens;
                let definition = option_definition(key).expect("validated override key");
                let value = if is_scalar(definition.kind) {
                    RawConfigValue::Text(tokens[0].clone())
                } else {
                    RawConfigValue::List(
                        tokens
                            .iter()
                            .map(|token| RawConfigValue::Text(token.clone()))
                            .collect(),
                    )
                };
                (key, value)
            })
    }

    pub(crate) fn note_loaded_nozzles(&self, raw: &mut ProjectSettingsRaw) {
        if self.contains_key("nozzle_diameter") {
            raw.note_loaded_nozzle_count();
        }
    }

    /// Applies the overrides onto the raw project-settings view
    /// (`ConfigBase::apply_only`, `Config.cpp:461`: later values win).
    pub(crate) fn apply(&self, raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
        if self.cli_print_option_keys.contains(FILAMENT_COLOUR) {
            raw.merge_filament_colours(&self.values[FILAMENT_COLOUR].tokens)?;
        }
        self.note_loaded_nozzles(raw);
        let mut changed = Vec::new();
        for (key, value) in self.raw_entries() {
            if !dirty_columns::same_value(key, raw.get(key), &value)? {
                changed.push(key.as_str());
            }
            raw.insert(key.clone(), value);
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
