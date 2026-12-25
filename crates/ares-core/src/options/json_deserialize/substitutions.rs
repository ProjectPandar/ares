use std::{borrow::Cow, collections::BTreeMap};

use super::{decode, encode_array, is_string_array, scalar_token, wire};
use crate::ConfigSubstitution;
use crate::options::registry::{
    OptionDefinition, OptionValueKind, option_definition, option_metadata,
};
use crate::project::raw_settings::RawConfigValue;

mod error;
mod interrupted;
mod nested;
pub(crate) use error::EmbeddedLoadError;
use interrupted::{interrupted_numeric_value, interrupted_vector_value};
use nested::{
    apply_nested_outcome_value, has_mixed_element_types, nested_array_outcome,
    normalize_valid_vector, valid_str_array,
};

pub(crate) struct EmbeddedLoad {
    pub(crate) substitutions: Vec<ConfigSubstitution>,
    pub(crate) interrupted_at: Option<&'static str>,
    /// `Config.cpp:1055,1065`: what Native logs about a value of a wrong JSON type.
    pub(crate) type_errors: Vec<String>,
}

/// Config.cpp:875–1171 reads in key order. Only mixed arrays and broken
/// string vectors use the per-option recovery in ard-project-settings-malformed-reset.
pub(crate) fn load_embedded_values(
    values: &mut BTreeMap<String, RawConfigValue>,
    reset_mixed: bool,
) -> Result<EmbeddedLoad, EmbeddedLoadError> {
    let mut substitutions = Vec::new();
    let mut interrupted_at = None;
    let mut invalid_array_at: Option<String> = None;
    let mut remove_keys: Vec<String> = Vec::new();
    let mut type_errors = Vec::new();
    for (key, value) in values.iter_mut() {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        match value {
            RawConfigValue::Text(_) => {}
            RawConfigValue::List(items) if reset_mixed && has_mixed_element_types(items) => {}
            RawConfigValue::List(items) if !valid_str_array(items) => {
                type_errors.push(format!("invalid json array for {key}"));
                invalid_array_at = Some(key.clone());
                break;
            }
            RawConfigValue::List(items)
                if items
                    .iter()
                    .any(|item| matches!(item, RawConfigValue::List(_))) =>
            {
                let outcome =
                    nested_array_outcome(definition, items).map_err(EmbeddedLoadError::Parse)?;
                let (aborted, remove) = apply_nested_outcome_value(value, outcome);
                if remove {
                    remove_keys.push(key.clone());
                }
                if aborted {
                    interrupted_at = Some(definition.key);
                    break;
                }
            }
            RawConfigValue::List(_) => {}
            _ => {
                type_errors.push(format!("invalid json type for {key}"));
                remove_keys.push(key.clone());
                continue;
            }
        }
        if let Some(partial) = interrupted_numeric_value(definition, value)? {
            *value = partial;
            interrupted_at = Some(definition.key);
            break;
        }
        if let Some(prefix) = interrupted_vector_value(definition, value)? {
            *value = prefix;
            interrupted_at = Some(definition.key);
            break;
        }
        if let Some(partial) = interrupted_floats_or_percents_value(definition, value)? {
            *value = partial;
            interrupted_at = Some(definition.key);
            break;
        }
        let old_wire = match value {
            RawConfigValue::List(items) if has_mixed_element_types(items) => {
                serde_json::to_string(value)
                    .map_err(|error| EmbeddedLoadError::Parse(error.to_string()))?
            }
            RawConfigValue::Text(text)
                if definition.kind == OptionValueKind::Strings
                    && decode(definition.kind, text).is_err() =>
            {
                std::mem::take(text)
            }
            _ => {
                // ConfigOptionFloatsTempl::deserialize routes an empty JSON
                // array through the empty string and pushes one zero
                // (`Config.hpp:937-940`); Ints keeps the empty vector and the
                // other vector kinds keep their own empty-list behavior.
                if let RawConfigValue::List(items) = value
                    && items.is_empty()
                    && matches!(
                        definition.kind,
                        OptionValueKind::Floats
                            | OptionValueKind::FloatsNullable
                            | OptionValueKind::Percents
                            | OptionValueKind::PercentsNullable
                    )
                {
                    *items = vec![RawConfigValue::Text("0".to_owned())];
                }
                continue;
            }
        };
        let default_wire = definition.default_wire_value;
        *value = decode(definition.kind, default_wire).map_err(|error| {
            EmbeddedLoadError::Parse(format!("invalid PrintConfig default for {key}: {error}"))
        })?;
        substitutions.push(ConfigSubstitution::new(key, &old_wire, default_wire));
    }
    for key in remove_keys {
        values.remove(&key);
    }
    if let Some(last) = invalid_array_at {
        values.retain(|key, _| key.as_str() < last.as_str());
    } else if let Some(last) = interrupted_at {
        values.retain(|key, _| key.as_str() <= last);
    }
    crate::options::json_deserialize::normalize_empty_vector_strings(values);
    crate::options::json_deserialize::normalize_scalar_arrays(values)
        .map_err(EmbeddedLoadError::Parse)?;
    Ok(EmbeddedLoad {
        substitutions,
        interrupted_at,
        type_errors,
    })
}

fn interrupted_floats_or_percents_value(
    definition: &OptionDefinition,
    value: &RawConfigValue,
) -> Result<Option<RawConfigValue>, EmbeddedLoadError> {
    use OptionValueKind as Kind;
    if definition.kind != Kind::FloatsOrPercents
        || option_metadata(definition.key).is_none_or(|metadata| metadata.nullable)
    {
        return Ok(None);
    }
    let token = match value {
        RawConfigValue::Text(text) => Cow::Borrowed(text.as_str()),
        RawConfigValue::List(items) if is_string_array(items) => Cow::Owned(
            encode_array(definition.kind, items)
                .map_err(|error| EmbeddedLoadError::Parse(error.to_owned()))?,
        ),
        _ => return Ok(None),
    };
    if token.contains('%')
        && crate::options::legacy::erases_percentage_for_absolute_keys(definition.key)
    {
        return Ok(None);
    }
    let mut offset = 0;
    for item in token.split_terminator(',') {
        if item.trim() == "nil" {
            return if offset == 0 {
                Ok(Some(RawConfigValue::List(Vec::new())))
            } else {
                decode(definition.kind, &token[..offset - 1])
                    .map(Some)
                    .map_err(EmbeddedLoadError::Parse)
            };
        }
        offset += item.len() + 1;
    }
    Ok(None)
}

/// `ConfigOptionBoolsTempl::deserialize_with_substitutions` (`Config.hpp:2016-2043`):
/// a non-enum token returns Failed and a non-nullable `nil` throws; both abort
/// `load_from_json` after clearing the vector. Enum-like words are handled by
/// the later substitution pass, so they are not failures here.
pub(crate) fn bool_vector_wire_error(
    definition: &OptionDefinition,
    value: &RawConfigValue,
) -> Option<String> {
    let kind = definition.kind;
    if !matches!(
        kind,
        OptionValueKind::Bools | OptionValueKind::BoolsNullable
    ) {
        return None;
    }
    let wire = match value {
        RawConfigValue::Text(text) => Cow::Borrowed(text.as_str()),
        RawConfigValue::List(items) if is_string_array(items) => match encode_array(kind, items) {
            Ok(wire) => Cow::Owned(wire),
            Err(_) => return None,
        },
        _ => return None,
    };
    for element in wire.split_terminator(',').map(str::trim) {
        if matches!(element, "0" | "1") {
            continue;
        }
        if element == "nil" {
            if kind == OptionValueKind::BoolsNullable {
                continue;
            }
            return Some("Deserializing nil into a non-nullable object".to_owned());
        }
        if !looks_like_enum(element) {
            return Some(format!(
                "Invalid value provided for parameter {}: {wire}",
                definition.key
            ));
        }
    }
    None
}

/// `Config.cpp:654-672` substitution under the 3MF load's substitution
/// rule (the CLI passes `Enable`, `OrcaSlicer.cpp:1380, 1737`): a
/// scalar-bool wire that fails the "0"/"1" parse (`Config.hpp:1828-1848`)
/// retries the `looks_like_true` verdict (`Config.hpp:96-99`: trim +
/// case-insensitive "enabled"/"on"), and an enum-vector wire carrying an
/// unknown entry replaces the whole vector with the option default
/// (`Config.cpp:668-671`). Everything else keeps its value — the typed
/// builders still diagnose other failures. Returns each substitution in key
/// order, as `ConfigSubstitutionContext` records them.
pub(crate) fn normalize_unknown_wire_substitutions(
    values: &mut BTreeMap<String, RawConfigValue>,
) -> Vec<ConfigSubstitution> {
    let mut substitutions = Vec::new();
    for (key, value) in values {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        let wire = match (definition.kind, &*value) {
            (OptionValueKind::Bool | OptionValueKind::Enum, RawConfigValue::Text(text)) => {
                text.clone()
            }
            (
                OptionValueKind::Bools
                | OptionValueKind::BoolsNullable
                | OptionValueKind::Enums
                | OptionValueKind::EnumsNullable,
                RawConfigValue::Text(text),
            ) => text.clone(),
            (
                OptionValueKind::Bools
                | OptionValueKind::BoolsNullable
                | OptionValueKind::Enums
                | OptionValueKind::EnumsNullable,
                RawConfigValue::List(items),
            ) if is_string_array(items) => match encode_array(definition.kind, items) {
                Ok(wire) => wire,
                Err(_) => continue,
            },
            _ => continue,
        };
        if let Some((new_value, record)) = substitute_wire_value(definition, &wire) {
            substitutions.push(record);
            *value = RawConfigValue::Text(new_value);
        } else if matches!(
            definition.kind,
            OptionValueKind::Bools
                | OptionValueKind::BoolsNullable
                | OptionValueKind::Enums
                | OptionValueKind::EnumsNullable
        ) {
            normalize_valid_vector(definition.kind, value, &wire);
        }
    }
    substitutions
}

/// `ConfigHelpers::enum_looks_like_true_value` (`Config.hpp:96-99`).
fn looks_like_true(value: &str) -> bool {
    let value = value.trim();
    value.eq_ignore_ascii_case("enabled") || value.eq_ignore_ascii_case("on")
}

/// `ConfigHelpers::looks_like_enum_value` (`Config.hpp:107-116`).
fn looks_like_enum(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.len() > 64 {
        return false;
    }
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Shared `ConfigBase::set_deserialize_raw` forward-compatibility substitution
/// (`Config.cpp:668-709`, `ForwardCompatibilitySubstitutionRule::Enable`) for
/// `project_settings.config`, `Metadata/model_settings.config`, and
/// `Metadata/layer_config_ranges.xml`: returns `Some((new_wire, record))` when
/// an unrecognized enum or bool wire is substituted, or `None` when the wire is
/// already valid or must remain for typed error diagnosis.
pub(crate) fn substitute_wire_value(
    definition: &OptionDefinition,
    value: &str,
) -> Option<(String, ConfigSubstitution)> {
    let new_value = match definition.kind {
        OptionValueKind::Bool | OptionValueKind::Bools | OptionValueKind::BoolsNullable => {
            substitute_bool_wire(definition, value)?
        }
        OptionValueKind::Enum => substitute_enum_wire(definition, value)?,
        OptionValueKind::Enums | OptionValueKind::EnumsNullable => {
            substitute_enum_vector_wire(definition, value)?
        }
        _ => return None,
    };
    let record = ConfigSubstitution::new(definition.key, value, &new_value);
    Some((new_value, record))
}

fn substitute_enum_wire(definition: &OptionDefinition, value: &str) -> Option<String> {
    // Scalar `coEnum` (`Config.cpp:685-698`): keys outside the option's enum
    // type map (`ConfigOptionEnum::from_string`) substitute the option default.
    // Keys valid for the type but outside the UI `enum_values` whitelist pass
    // through untouched, matching Native.
    let type_keys = definition
        .enum_type_keys
        .or_else(|| option_metadata(definition.key).map(|metadata| metadata.enum_values))?;
    (!type_keys.contains(&value.trim())).then(|| definition.default_value.to_owned())
}

fn substitute_enum_vector_wire(definition: &OptionDefinition, value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let metadata = option_metadata(definition.key)?;
    // `ConfigOptionVector` splits on commas (`Config.hpp:2156-2178`) and drops
    // a trailing empty item (`std::getline`). `nil` on a non-nullable kind
    // throws rather than substituting, so pass it through for typed refusal.
    let mut entries: Vec<&str> = value.split(',').map(str::trim).collect();
    if entries.last() == Some(&"") {
        entries.pop();
    }
    if entries.contains(&"nil") && definition.kind != OptionValueKind::EnumsNullable {
        return None;
    }
    let type_keys = definition.enum_type_keys.unwrap_or(metadata.enum_values);
    let all_valid = entries
        .iter()
        .copied()
        .all(|entry| type_keys.contains(&entry) || entry == "nil");
    (!all_valid).then(|| definition.default_value.to_owned())
}

fn substitute_bool_wire(definition: &OptionDefinition, value: &str) -> Option<String> {
    match definition.kind {
        OptionValueKind::Bool => {
            if matches!(
                value.split(',').next().unwrap_or_default().trim(),
                "0" | "1"
            ) {
                return None;
            }
            Some(if looks_like_true(value) { "1" } else { "0" }.to_owned())
        }
        OptionValueKind::Bools | OptionValueKind::BoolsNullable => {
            substitute_bool_vector_wire(definition.kind, definition.default_wire_value, value)
        }
        _ => None,
    }
}

fn substitute_bool_vector_wire(
    kind: OptionValueKind,
    default_wire: &str,
    value: &str,
) -> Option<String> {
    // `Config.cpp:672-681`: defaults-to-true exactly when the
    // option's default vector is a single `1`.
    let defaults_true = default_wire == "1";
    let mut substituted = Vec::new();
    let mut changed = false;
    for element in value.split_terminator(',').map(str::trim) {
        match element {
            "0" | "1" => substituted.push(element),
            "nil" if kind == OptionValueKind::BoolsNullable => substituted.push(element),
            _ if looks_like_enum(element) => {
                changed = true;
                let truthy = looks_like_true(element) || defaults_true;
                substituted.push(if truthy { "1" } else { "0" });
            }
            _ => return None,
        }
    }
    changed.then(|| substituted.join(","))
}
