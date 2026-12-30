use std::{borrow::Cow, collections::BTreeMap};

use super::{decode, encode_array, is_string_array, scalar_token, wire};
use crate::ConfigSubstitution;
use crate::options::registry::{
    OptionDefinition, OptionValueKind, option_definition, option_metadata,
};
use crate::project::raw_settings::RawConfigValue;

mod error;
mod interrupted;
mod metadata;
mod nested;
mod nil_vector;
pub(crate) use error::EmbeddedLoadError;
use interrupted::{
    interrupted_floats_or_percents_value, interrupted_numeric_value, interrupted_vector_value,
};
use nested::{
    NestedOutcome, has_mixed_element_types, nested_array_outcome, normalize_valid_vector,
    valid_str_array,
};
pub(crate) use nil_vector::non_nullable_vector_nil_error;

pub(crate) struct EmbeddedLoad {
    pub(crate) substitutions: Vec<ConfigSubstitution>,
    pub(crate) interrupted_at: Option<&'static str>,
    /// `Config.cpp:1055,1065`: what Native logs about a value of a wrong JSON type.
    pub(crate) type_errors: Vec<String>,
}

/// Config.cpp:875–1171 reads in sorted key order; a rejected value ends the load
/// at its key. With `reset_malformed` a mixed array or a broken string list only
/// resets its own option (ard-project-settings-malformed-reset).
pub(crate) fn load_embedded_values(
    values: &mut BTreeMap<String, RawConfigValue>,
    reset_malformed: bool,
) -> Result<EmbeddedLoad, EmbeddedLoadError> {
    let mut substitutions = Vec::new();
    let mut interrupted_at = None;
    let mut invalid_array_at: Option<String> = None;
    let mut remove_keys: Vec<String> = Vec::new();
    let mut type_errors = Vec::new();
    let mut metadata_cutoff: Option<(String, &'static str)> = None;
    for (key, value) in values.iter_mut() {
        if metadata::is_skipped(key) {
            continue;
        }
        if let Some(canonical) = metadata::canonical_key(key) {
            if !matches!(value, RawConfigValue::Text(_)) {
                metadata_cutoff = Some((key.clone(), canonical));
                break;
            }
            continue;
        }
        let Some(definition) = option_definition(key) else {
            continue;
        };
        if reset_malformed && let Some(substitution) = reset_malformed_value(definition, value)? {
            substitutions.push(substitution);
            continue;
        }
        match value {
            RawConfigValue::Text(_) => {}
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
                match outcome {
                    NestedOutcome::Decoded(decoded) => *value = decoded,
                    NestedOutcome::StringsPartial(partial) => {
                        *value = partial;
                        interrupted_at = Some(definition.key);
                        break;
                    }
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
    }
    for key in remove_keys {
        values.remove(&key);
    }
    if let Some((cutoff, canonical)) = metadata_cutoff {
        values.retain(|key, _| key.as_str() < cutoff.as_str());
        interrupted_at = Some(canonical);
    } else if let Some(last) = invalid_array_at {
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

/// Puts the definition default in place of a mixed array or a broken string list.
fn reset_malformed_value(
    definition: &OptionDefinition,
    value: &mut RawConfigValue,
) -> Result<Option<ConfigSubstitution>, EmbeddedLoadError> {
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
        _ => return Ok(None),
    };
    let (key, default_wire) = (definition.key, definition.default_wire_value);
    *value = decode(definition.kind, default_wire).map_err(|error| {
        EmbeddedLoadError::Parse(format!("invalid PrintConfig default for {key}: {error}"))
    })?;
    Ok(Some(ConfigSubstitution::new(key, &old_wire, default_wire)))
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

/// `Config.cpp:654-672`, `OrcaSlicer.cpp:1380,1737`: a scalar bool
/// outside `0`/`1` retries `looks_like_true` (`Config.hpp:96-99`), and an
/// enum vector with an unknown entry takes the option default
/// (`Config.cpp:668-671`). Other failures remain for the typed builders.
pub(crate) fn normalize_wire_entry(
    key: &str,
    value: &mut RawConfigValue,
) -> Option<ConfigSubstitution> {
    let definition = option_definition(key)?;
    let wire = match definition.kind {
        OptionValueKind::Bool
        | OptionValueKind::Enum
        | OptionValueKind::Bools
        | OptionValueKind::BoolsNullable
        | OptionValueKind::Enums
        | OptionValueKind::EnumsNullable => wire_value(definition.kind, value)?,
        _ => return None,
    };
    if let Some((new_value, record)) = substitute_wire_value(definition, &wire) {
        *value = RawConfigValue::Text(new_value);
        return Some(record);
    }
    if matches!(
        definition.kind,
        OptionValueKind::Bools
            | OptionValueKind::BoolsNullable
            | OptionValueKind::Enums
            | OptionValueKind::EnumsNullable
    ) {
        let wire = wire.into_owned();
        normalize_valid_vector(definition.kind, value, &wire);
    }
    None
}

pub(crate) fn normalize_unknown_wire_substitutions(
    values: &mut BTreeMap<String, RawConfigValue>,
) -> Vec<ConfigSubstitution> {
    values
        .iter_mut()
        .filter_map(|(key, value)| normalize_wire_entry(key, value))
        .collect()
}

/// `Config.cpp:886-990`: flattens JSON string arrays before scalar or vector deserialization.
fn wire_value(kind: OptionValueKind, value: &RawConfigValue) -> Option<Cow<'_, str>> {
    match value {
        RawConfigValue::Text(text) => Some(Cow::Borrowed(text.as_str())),
        RawConfigValue::List(items) if is_string_array(items) => {
            encode_array(kind, items).ok().map(Cow::Owned)
        }
        _ => None,
    }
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
    (!type_keys.contains(&value)).then(|| definition.default_value.to_owned())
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
