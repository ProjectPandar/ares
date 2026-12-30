//! Writing the overrides into the raw project settings.
use super::{ConfigOverrides, dirty_columns, is_scalar};
use crate::{
    OptionValueKind, SliceError,
    options::{json_deserialize, registry::option_definition},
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
        let mut values = std::collections::BTreeMap::new();
        for (key, value) in map {
            values.insert(key.clone(), raw_override_value(&key, &value)?);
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
                let definition =
                    option_definition(key).expect("override key has an option definition");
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

fn raw_token(value: &RawConfigValue) -> Option<String> {
    match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::Number(number) => Some(number.to_string()),
        RawConfigValue::Flag(flag) => Some(u8::from(*flag).to_string()),
        RawConfigValue::Null => Some("nil".to_owned()),
        RawConfigValue::List(_) | RawConfigValue::Object(_) => None,
    }
}

fn raw_override_value(
    key: &str,
    value: &RawConfigValue,
) -> Result<super::OverrideValue, SliceError> {
    match value {
        RawConfigValue::List(items) => raw_list_value(key, items),
        RawConfigValue::Text(_)
        | RawConfigValue::Number(_)
        | RawConfigValue::Flag(_)
        | RawConfigValue::Null => {
            let token = raw_token(value).unwrap_or_default();
            super::validate_entry(key, vec![token], false)
        }
        RawConfigValue::Object(_) => Err(super::invalid(key, "list contains a non-single value")),
    }
}

fn missing_definition(key: &str) -> SliceError {
    let reason = if crate::options::typed_legacy::transform_obsolete(key).is_some() {
        "obsolete Orca option key"
    } else {
        "unknown Orca option key"
    };
    super::invalid(key, reason)
}

fn raw_list_value(key: &str, items: &[RawConfigValue]) -> Result<super::OverrideValue, SliceError> {
    let tokens = items
        .iter()
        .map(raw_token)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| super::invalid(key, "list contains a non-single value"))?;
    let Some(definition) = option_definition(key) else {
        return Err(missing_definition(key));
    };
    if is_scalar(definition.kind) {
        return super::validate_entry(key, tokens, false);
    }
    let decoded = super::WireValue::Sequence(tokens);
    let cli_numbers = super::validate_numeric_range(key, definition.kind, &decoded)?;
    crate::options::model_config_deserialize::validate_decoded_model_config_value(key, &decoded)?;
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

impl ConfigOverrides {
    pub(crate) fn is_empty(&self) -> bool {
        self.values.is_empty() && self.printer_technology_state.is_none()
    }

    pub(crate) fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub(crate) fn tokens(&self, key: &str) -> Option<&[String]> {
        self.values.get(key).map(|value| value.tokens.as_slice())
    }

    /// Upstream `DynamicConfig::read_cli` (`Config.cpp:1873-1918`) stores
    /// vector, `coBool` and `coString` values without `handle_legacy`.
    pub(crate) fn cli_print_option_skips_legacy(&self, key: &str) -> bool {
        self.cli_print_option_keys.contains(key)
            && option_definition(key).is_some_and(|definition| {
                matches!(
                    definition.kind,
                    OptionValueKind::Bool | OptionValueKind::String
                ) || json_deserialize::is_vector(definition.kind)
            })
    }
}

impl serde::Serialize for ConfigOverrides {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&self.raw_map(), serializer)
    }
}
