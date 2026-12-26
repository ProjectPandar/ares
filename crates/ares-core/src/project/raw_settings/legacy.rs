use std::collections::BTreeMap;

use super::{ProjectSettingsRaw, RawConfigValue};

type RawEntry = (String, RawConfigValue);

pub(crate) fn normalize_legacy_array(
    mut key: String,
    values: Vec<RawConfigValue>,
    migrate_feature_filament: bool,
) -> Option<RawEntry> {
    let apply_legacy = |opt_key: &mut String, wire: &mut String| {
        if migrate_feature_filament {
            crate::options::legacy::handle_legacy_scalar(opt_key, wire);
        } else {
            crate::options::legacy::handle_legacy(opt_key, wire);
        }
    };
    let mut wire = String::new();
    apply_legacy(&mut key, &mut wire);
    if key.is_empty() {
        return None;
    }
    let Some(definition) = crate::options::registry::option_definition(&key) else {
        return Some((key, RawConfigValue::List(values)));
    };
    let Ok(array_wire) = crate::options::json_deserialize::encode_array(definition.kind, &values)
    else {
        return Some((key, RawConfigValue::List(values)));
    };
    wire.push_str(&array_wire);
    apply_legacy(&mut key, &mut wire);
    if key.is_empty() {
        return None;
    }
    let value = if matches!(
        definition.kind,
        crate::options::registry::OptionValueKind::Bools
            | crate::options::registry::OptionValueKind::BoolsNullable
            | crate::options::registry::OptionValueKind::Enums
            | crate::options::registry::OptionValueKind::EnumsNullable
    ) {
        if wire == array_wire {
            RawConfigValue::List(values)
        } else if wire.is_empty() {
            RawConfigValue::List(Vec::new())
        } else {
            RawConfigValue::List(
                wire.split(',')
                    .map(|item| RawConfigValue::Text(item.to_owned()))
                    .collect(),
            )
        }
    } else if crate::options::json_deserialize::is_vector(definition.kind) {
        if wire == array_wire {
            RawConfigValue::List(values)
        } else {
            crate::options::json_deserialize::decode(definition.kind, &wire)
                .unwrap_or(RawConfigValue::Text(wire))
        }
    } else {
        RawConfigValue::Text(wire)
    };
    Some((key, value))
}

fn normalize_legacy_scalar(mut key: String, mut token: String) -> Option<RawEntry> {
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut token);
    (!key.is_empty()).then_some((key, RawConfigValue::Text(token)))
}

fn normalize_legacy_non_string(mut key: String, value: RawConfigValue) -> Option<RawEntry> {
    let mut token = value.token().unwrap_or_default();
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut token);
    (!key.is_empty()).then_some((key, RawConfigValue::Text(token)))
}

fn normalize_legacy_non_wire(mut key: String, value: RawConfigValue) -> Option<RawEntry> {
    let mut token = String::new();
    crate::options::legacy::handle_legacy_scalar(&mut key, &mut token);
    (!key.is_empty()).then_some((key, value))
}

fn decode_scalar_entry(key: &str, value: RawConfigValue) -> (RawConfigValue, Option<&'static str>) {
    let RawConfigValue::Text(token) = &value else {
        return (value, None);
    };
    let Some(definition) = crate::options::registry::option_definition(key) else {
        return (value, None);
    };
    if definition.kind != crate::options::registry::OptionValueKind::String {
        return (value, None);
    }
    match crate::options::model_config_deserialize::wire::decode_scalar_string(token) {
        Ok(decoded) => (RawConfigValue::Text(decoded), None),
        Err(_) => {
            // Emulate `option(key, true)` creating the default before `deserialize`
            // returns false and aborts the load loop.
            let default = crate::options::json_deserialize::decode(
                definition.kind,
                definition.default_wire_value,
            )
            .unwrap_or_else(|_| RawConfigValue::Text(String::new()));
            (default, Some(definition.key))
        }
    }
}

impl ProjectSettingsRaw {
    /// `PrintConfigDef::handle_legacy` (`PrintConfig.cpp:8033`) runs within
    /// `set_deserialize` (`Config.cpp:577-579`) before binding each key and wire.
    /// String arrays run it with an empty wire, then with the joined members
    /// before substitution and decoding (`Config.cpp:1008-1058`).
    /// Cleared keys drop; arrays without a definition keep their original value.
    pub(crate) fn handle_legacy(&mut self) {
        let _ = self.handle_legacy_entries(true, None, false);
    }

    /// `Config.cpp:983-990` decodes scalar `coString` values and records
    /// per-entry `ConfigSubstitution` values (`Config.cpp:600-713`) immediately
    /// after `handle_legacy`, before any later JSON key can overwrite the same
    /// target key; a trailing backslash aborts the load at that key.
    pub(crate) fn handle_legacy_load(&mut self) -> Vec<crate::ConfigSubstitution> {
        self.handle_legacy_entries(true, None, true)
    }

    /// `OrcaSlicer.cpp:3202-3223` edits bound bookkeeping without rebinding it.
    /// Only keys supplied by `overrides` run `handle_legacy`; previously loaded
    /// entries are already post-`handle_legacy` and must not chain a second pass.
    pub(crate) fn handle_legacy_after_merge(&mut self, overrides: &crate::ConfigOverrides) {
        if overrides.is_empty() {
            return;
        }
        let _ = self.handle_legacy_entries(
            overrides.contains_key("different_settings_to_system"),
            Some(overrides),
            false,
        );
    }

    /// Post-override normalization keeps direct CLI print options and
    /// previously loaded entries untouched (`Config.cpp:600-616,1873-1918`).
    pub(crate) fn handle_legacy_after_overrides(&mut self, overrides: &crate::ConfigOverrides) {
        if overrides.is_empty() {
            return;
        }
        let _ = self.handle_legacy_entries(true, Some(overrides), false);
    }

    fn handle_legacy_entries(
        &mut self,
        normalize_bookkeeping: bool,
        overrides: Option<&crate::ConfigOverrides>,
        load_pass: bool,
    ) -> Vec<crate::ConfigSubstitution> {
        let mut normalized = BTreeMap::new();
        let mut override_entries = Vec::new();
        let mut derived = Vec::new();
        let mut substitutions = Vec::new();
        let mut interrupted = None;
        for (key, value) in std::mem::take(&mut self.0) {
            let preserve = overrides.is_some_and(|overrides| {
                !overrides.contains_key(&key)
                    || overrides.cli_print_option_skips_legacy(&key)
                    || (!normalize_bookkeeping && key == "different_settings_to_system")
            });
            if preserve {
                normalized.insert(key, value);
            } else {
                override_entries.push((key, value));
            }
        }
        for (key, value) in override_entries {
            if !self.load_interrupted()
                && let RawConfigValue::Text(token) = &value
                && let Some(assignment) = crate::options::legacy::handle_legacy_derived(&key, token)
            {
                derived.push(assignment);
            }
            let normalized_entry = match value {
                value if !normalize_bookkeeping && key == "different_settings_to_system" => {
                    Some((key, value))
                }
                RawConfigValue::List(values)
                    if !(values.is_empty() && self.2 == Some(&key))
                        && crate::options::json_deserialize::is_string_array(&values) =>
                {
                    normalize_legacy_array(key, values, true)
                }
                RawConfigValue::Text(token) => normalize_legacy_scalar(key, token),
                other @ (RawConfigValue::Number(_) | RawConfigValue::Flag(_)) => {
                    normalize_legacy_non_string(key, other)
                }
                other => normalize_legacy_non_wire(key, other),
            };
            let Some((key, value)) = normalized_entry else {
                continue;
            };
            let (mut value, interrupted_at) = if load_pass {
                decode_scalar_entry(&key, value)
            } else {
                (value, None)
            };
            if load_pass
                && interrupted_at.is_none()
                && let Some(record) =
                    crate::options::json_deserialize::substitute_entry(&key, &mut value)
            {
                substitutions.push(record);
            }
            normalized.insert(key, value);
            if let Some(definition_key) = interrupted_at {
                derived.clear();
                interrupted = Some(definition_key);
                break;
            }
        }
        normalized.extend(derived.into_iter().map(|(key, value)| {
            (
                key.to_owned(),
                RawConfigValue::Text(u8::from(value).to_string()),
            )
        }));
        self.0 = normalized;
        if let Some(key) = interrupted {
            self.2 = Some(key);
        }
        substitutions
    }
}
