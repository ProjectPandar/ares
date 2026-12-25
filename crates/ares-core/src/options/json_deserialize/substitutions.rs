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

/// Config.cpp:875–1171 reads in key order. Only mixed arrays and broken
/// string vectors use the per-option recovery in ard-project-settings-malformed-reset.
pub(crate) fn load_embedded_values(
    values: &mut BTreeMap<String, RawConfigValue>,
    reset_mixed: bool,
) -> Result<(Vec<ConfigSubstitution>, Option<&'static str>), EmbeddedLoadError> {
    let mut substitutions = Vec::new();
    let mut interrupted_at = None;
    let mut invalid_array_at: Option<String> = None;
    let mut remove_keys: Vec<String> = Vec::new();
    for (key, value) in values.iter_mut() {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        match value {
            RawConfigValue::Text(_) => {}
            RawConfigValue::List(items) if reset_mixed && has_mixed_element_types(items) => {}
            RawConfigValue::List(items) if !valid_str_array(items) => {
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
    Ok((substitutions, interrupted_at))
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
        match definition.kind {
            OptionValueKind::Bool => {
                let RawConfigValue::Text(text) = value else {
                    continue;
                };
                let Some(new_value) = substitute_bool_wire(definition, text) else {
                    continue;
                };
                substitutions.push(ConfigSubstitution::new(key, text, &new_value));
                *value = RawConfigValue::Text(new_value);
            }
            OptionValueKind::Bools | OptionValueKind::BoolsNullable => {
                let wire = match value {
                    RawConfigValue::Text(text) => text.clone(),
                    RawConfigValue::List(items) if is_string_array(items) => {
                        match encode_array(definition.kind, items) {
                            Ok(wire) => wire,
                            Err(_) => continue,
                        }
                    }
                    _ => continue,
                };
                let Some(new_value) = substitute_bool_wire(definition, &wire) else {
                    normalize_valid_vector(definition.kind, value, &wire);
                    continue;
                };
                substitutions.push(ConfigSubstitution::new(key, &wire, &new_value));
                *value = RawConfigValue::Text(new_value);
            }
            OptionValueKind::Enum => {
                let RawConfigValue::Text(text) = value else {
                    continue;
                };
                // Scalar coEnum substitution (`Config.cpp:657-676`): a key
                // missing from the option's enum TYPE map
                // (`ConfigOptionEnum::from_string`, `Config.hpp:2032-2040`)
                // replaces the whole option with the definition default
                // under the EnableSilent 3MF load rule. Keys valid for the
                // type but outside the option's own `enum_values` whitelist
                // (e.g. `monotonic` on `sparse_infill_pattern`) pass through
                // for the `Slic3r::validate` loop to reject, like native.
                let type_keys = definition
                    .enum_type_keys
                    .or_else(|| option_metadata(key).map(|metadata| metadata.enum_values));
                if type_keys.is_none_or(|keys| keys.contains(&text.trim())) {
                    continue;
                }
                substitutions.push(ConfigSubstitution::new(key, text, definition.default_value));
                *value = RawConfigValue::Text(definition.default_value.to_owned());
            }
            OptionValueKind::Enums | OptionValueKind::EnumsNullable => {
                let wire = match value {
                    // An empty vector is a valid vector (no substitution).
                    RawConfigValue::Text(text) if !text.is_empty() => text.clone(),
                    RawConfigValue::List(items) if is_string_array(items) => {
                        match encode_array(definition.kind, items) {
                            Ok(wire) => wire,
                            Err(_) => continue,
                        }
                    }
                    _ => continue,
                };
                let Some(metadata) = option_metadata(key) else {
                    continue;
                };
                // `ConfigOptionVector` splits the wire on commas
                // (`Config.hpp:2156-2178`) and each entry goes through the
                // enum key map. `nil` is only legal on the nullable kinds —
                // on the non-nullable ones Native throws instead of
                // substituting, so the wire passes through untouched for
                // the typed builder to diagnose. `std::getline` emits no
                // trailing empty item for a final comma, so the last empty
                // segment is dropped before validation.
                let mut entries: Vec<&str> = wire.split(',').map(str::trim).collect();
                if entries.last() == Some(&"") {
                    entries.pop();
                }
                if entries.contains(&"nil") && definition.kind != OptionValueKind::EnumsNullable {
                    continue;
                }
                let type_keys = definition.enum_type_keys.unwrap_or(metadata.enum_values);
                let entries_valid = |entry: &str| type_keys.contains(&entry) || entry == "nil";
                if entries.iter().copied().all(entries_valid) {
                    normalize_valid_vector(definition.kind, value, &wire);
                    continue;
                }
                substitutions.push(ConfigSubstitution::new(
                    key,
                    &wire,
                    definition.default_value,
                ));
                *value = RawConfigValue::Text(definition.default_value.to_owned());
            }
            _ => {}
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

/// The bool wire substitution of `ConfigBase::set_deserialize_raw`
/// (`Config.cpp:668-681` vectors, `:690-694` scalar fallback):
/// `None` keeps the wire (a valid `0`/`1` wire, or an element the
/// upstream vector rule rejects, which the typed parse then
/// diagnoses); `Some` is the substituted `0`/`1` wire. Shared by
/// the embedded-settings path above and the per-object/per-part
/// model-config path (`model_config_deserialize`).
pub(crate) fn substitute_bool_wire(definition: &OptionDefinition, value: &str) -> Option<String> {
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
