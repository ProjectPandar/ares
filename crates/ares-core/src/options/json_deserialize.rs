//! Config.cpp:927-929/952-1006 maps preset JSON strings/arrays to ConfigOption wire values.
mod nullable_percent;
mod partial_strings;
mod preset_decode;
mod scalar;
mod substitutions;
pub(crate) mod with_overrides;
use preset_decode::decode_preset_values;

pub(crate) use substitutions::{
    EmbeddedLoadError, bool_vector_wire_error, load_embedded_values, non_nullable_vector_nil_error,
    normalize_unknown_wire_substitutions, normalize_wire_entry, substitute_wire_value,
};

use std::{borrow::Cow, collections::BTreeMap};

use serde::{
    Deserialize,
    de::{
        DeserializeOwned,
        value::{BorrowedStrDeserializer, MapDeserializer},
    },
};

use super::{
    config_export::value::escape_scalar_string,
    model_config_deserialize::wire::{self, WireValue},
    registry::{OptionValueKind, option_definition},
};
use crate::{
    SliceError,
    project::raw_settings::{RawConfigValue, RawValueRef},
};

pub(crate) fn deserialize_preset_config<T: DeserializeOwned>(
    input: RawConfigValue,
) -> Result<T, String> {
    deserialize_preset_config_for_profile(input, "").map_err(|error| error.to_string())
}

pub(crate) fn deserialize_preset_config_for_profile<T: DeserializeOwned>(
    input: RawConfigValue,
    file: &str,
) -> Result<T, SliceError> {
    T::deserialize(RawConfigValue::Object(decode_preset_values(input, file)?)).map_err(|error| {
        SliceError::InvalidPresetFile(crate::PresetFileFailure::PresetOption(
            crate::PresetOptionFailure {
                key: String::new(),
                file: file.to_owned(),
                error: crate::options::LexicalError::Invalid(error.to_string()),
            },
        ))
    })
}

pub(crate) fn deserialize_legacy_normalized_preset_config(
    input: RawConfigValue,
    file: &str,
) -> Result<super::ProjectSettingsBuilder, SliceError> {
    let values = decode_preset_values(input, file)?;
    crate::options::project_deserialize::deserialize_legacy_normalized_config_map(
        RawConfigValue::Object(values),
    )
    .map_err(|error| {
        SliceError::InvalidPresetFile(crate::PresetFileFailure::PresetOption(
            crate::PresetOptionFailure {
                key: String::new(),
                file: file.to_owned(),
                error: crate::options::LexicalError::Invalid(error),
            },
        ))
    })
}

/// `Config.cpp:875-1180`: validate every known option value at user preset file load
/// so one malformed user file is discarded instead of aborting directory loading.
pub(crate) fn validate_preset_values(
    values: &BTreeMap<String, RawConfigValue>,
) -> Result<(), SliceError> {
    decode_preset_values(RawConfigValue::Object(values.clone()), "").map(drop)
}

// A refreshed project retains its loaded scalar strings but still runs the composite builder.
pub(crate) fn deserialize_refreshed_config(
    input: RawConfigValue,
) -> Result<super::ProjectSettingsBuilder, String> {
    let values = decode_preset_values(input, "").map_err(|error| error.to_string())?;
    super::ProjectSettingsBuilder::deserialize(RawConfigValue::Object(values))
        .map_err(|error| error.to_string())
}

// Config application does not load another JSON file or rerun its composite conversion.
pub(crate) fn deserialize_config_values(
    input: RawConfigValue,
) -> Result<super::ProjectSettingsBuilder, String> {
    let values = decode_preset_values(input, "").map_err(|error| error.to_string())?;
    crate::options::project_deserialize::deserialize_config_values(RawConfigValue::Object(values))
}

/// Borrowing variant of `deserialize_config_values` avoiding full `BTreeMap` and key/value clones.
pub(crate) fn deserialize_config_values_ref(
    values: &BTreeMap<String, RawConfigValue>,
) -> Result<super::ProjectSettingsBuilder, String> {
    let mut entries = Vec::with_capacity(values.len());
    for (key, value) in values {
        let entry = match option_definition(key) {
            Some(definition) => decode_borrowed_value(key, definition.kind, value)?,
            None => RawValueRef::Borrowed(value),
        };
        entries.push((BorrowedStrDeserializer::new(key.as_str()), entry));
    }
    crate::options::project_deserialize::deserialize_config_map(MapDeserializer::new(
        entries.into_iter(),
    ))
}

fn decode_borrowed_value<'a>(
    key: &str,
    kind: OptionValueKind,
    value: &'a RawConfigValue,
) -> Result<RawValueRef<'a>, String> {
    match value {
        RawConfigValue::Text(text) if scalar::is_scalar(kind) => {
            let normalized = scalar::normalize(kind, text)
                .map_err(|error| format!("invalid Orca option {key}: {error}"))?;
            wire::validate_lexical(kind, &normalized)
                .map_err(|error| format!("invalid Orca option {key}: {error}"))?;
            if normalized.as_ref() == text.as_str() {
                Ok(RawValueRef::Borrowed(value))
            } else {
                Ok(RawValueRef::Owned(RawConfigValue::Text(
                    normalized.into_owned(),
                )))
            }
        }
        RawConfigValue::Text(text) if is_vector(kind) => decode(kind, text)
            .map(RawValueRef::Owned)
            .map_err(|error| format!("invalid Orca option {key}: {error}")),
        RawConfigValue::List(values) if is_string_array(values) => decode_array(kind, values)
            .map(RawValueRef::Owned)
            .map_err(|error| format!("invalid Orca option {key}: {error}")),
        _ => Ok(RawValueRef::Borrowed(value)),
    }
}

pub(crate) use super::model_config_deserialize::wire::decode_document_scalar_strings;
pub(crate) use scalar::normalize_scalar_number;

/// Bare empty preset strings on vector-kind options deserialize to EMPTY
/// vectors upstream (`ConfigOptionStrings::deserialize` Config.hpp:1153-1159
/// clears then leaves the values empty because `unescape_strings_cstyle`
/// returns without appending, Config.cpp:146-149; the scalar JSON branch
/// Config.cpp:927-929 routes bare strings there). Raw views must carry the
/// same shape, so both raw entry points (catalog documents and 3MF embedded
/// settings) normalize through this function.
/// The shared per-kind scalar deserialize for a joined array wire
/// (`Config.cpp:947-1000` → `set_deserialize`): numeric kinds keep their
/// `istringstream` prefix (`Config.hpp:784-790`), booleans their first
/// trimmed `','`-segment (`Config.hpp:1828-1850`), and every other kind the
/// whole string (an empty join deserializes as an empty `coString`,
/// `Config.hpp:1106-1110`).
pub(crate) fn scalar_token(kind: OptionValueKind, value: &str) -> Result<Cow<'_, str>, String> {
    scalar::normalize(kind, value)
}

pub(crate) fn normalize_empty_vector_strings(values: &mut BTreeMap<String, RawConfigValue>) {
    for (key, value) in values {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        if !is_vector(definition.kind)
            || !matches!(value, RawConfigValue::Text(text) if text.is_empty())
        {
            continue;
        }
        *value = match definition.kind {
            OptionValueKind::Floats | OptionValueKind::FloatsNullable => {
                RawConfigValue::List(vec![RawConfigValue::Text("0".to_owned())])
            }
            _ => RawConfigValue::List(Vec::new()),
        };
    }
}

/// Normalize authored vector wire values for every vector kind before slot
/// selection and raw re-reads; nullable percent bounds saturate before decode.
pub(crate) fn normalize_authored_preset_vectors(
    values: &mut BTreeMap<String, RawConfigValue>,
) -> Result<(), String> {
    for (key, value) in values {
        normalize_authored_preset_vector(key, value)?;
    }
    Ok(())
}

pub(crate) fn normalize_authored_preset_vector(
    key: &str,
    value: &mut RawConfigValue,
) -> Result<(), String> {
    if !matches!(value, RawConfigValue::Text(_) | RawConfigValue::List(_)) {
        return Ok(());
    }
    let Some(definition) = option_definition(key) else {
        return Ok(());
    };
    let kind = definition.kind;
    if kind == OptionValueKind::PercentsNullable {
        nullable_percent::saturate_nullable_percent_raw(value);
    }
    let decoded = match value {
        RawConfigValue::Text(text) if is_vector(kind) => decode(kind, text),
        RawConfigValue::List(items)
            if matches!(
                kind,
                OptionValueKind::Ints
                    | OptionValueKind::IntsNullable
                    | OptionValueKind::Floats
                    | OptionValueKind::FloatsNullable
            ) && is_string_array(items) =>
        {
            decode_array(kind, items)
        }
        _ => return Ok(()),
    };
    *value = decoded.map_err(|error| format!("invalid Orca option {key}: {error}"))?;
    Ok(())
}

/// `ConfigBase::load_from_json` routes every JSON string through
/// `set_deserialize` (`Config.cpp:927-929`) without checking the target
/// option's JSON shape first, so a bare scalar reaches
/// `ConfigOptionVector::deserialize` (`Config.hpp:868-887`), which splits
/// on the kind's separator and yields a single-element vector. Preset
/// documents already decode through `deserialize_preset_config`; 3MF
/// embedded settings need the same normalization before the typed
/// builders run. Non-empty scalars decode to lists; the empty-string case
/// keeps the `ConfigOptionStrings::deserialize` empty-vector result and
/// is handled by `normalize_empty_vector_strings`, which must run first;
/// ordinary and nullable coFloats use the shared empty-wire rule and become
/// `[0]`, while coStrings remain empty. coStrings JSON arrays take the same
/// quote/join/decode route as presets (`Config.cpp:945-1001`), retaining
/// logical slots for the typed builder. Nullable coFloats and coInts arrays
/// use their element decoders before validation and export (`Config.hpp:932–958,1116–1136`).
pub(crate) fn normalize_scalar_vector_strings(
    values: &mut BTreeMap<String, RawConfigValue>,
    interrupted_at: Option<&str>,
) -> Result<(), String> {
    for (key, value) in values {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        let decoded = match value {
            // A vector cleared before an exception has no elements. Feeding it
            // back through the empty JSON wire would append zero (Config.hpp:937).
            RawConfigValue::List(items) if items.is_empty() && interrupted_at == Some(key) => None,
            RawConfigValue::Text(text) if !text.is_empty() && is_vector(definition.kind) => {
                Some(decode(definition.kind, text))
            }
            RawConfigValue::List(values)
                if definition.kind == OptionValueKind::Strings
                    || (matches!(
                        definition.kind,
                        OptionValueKind::Floats
                            | OptionValueKind::FloatsNullable
                            | OptionValueKind::Ints
                            | OptionValueKind::IntsNullable
                    ) && is_string_array(values)) =>
            {
                Some(decode_array(definition.kind, values))
            }
            _ => None,
        };
        if let Some(decoded) = decoded {
            *value = decoded.map_err(|error| format!("invalid Orca option {key}: {error}"))?;
        }
    }
    Ok(())
}

/// `Config.cpp:1004-1060` joins typed JSON string arrays before scalar
/// deserialization: numeric kinds read their prefix, while coString keeps
/// the comma-joined text. Keep raw presence views consistent with the typed
/// scalar without coercing non-string array elements.
pub(crate) fn normalize_scalar_arrays(
    values: &mut BTreeMap<String, RawConfigValue>,
) -> Result<(), String> {
    for (mut key, mut value) in std::mem::take(values) {
        if let Some(definition) = option_definition(&key)
            && matches!(
                definition.kind,
                OptionValueKind::Float
                    | OptionValueKind::Int
                    | OptionValueKind::Percent
                    | OptionValueKind::FloatOrPercent
                    | OptionValueKind::String
            )
            && let RawConfigValue::List(items) = &value
            && is_string_array(items)
        {
            let mut wire = encode_array(definition.kind, items)
                .map_err(|error| format!("invalid Orca option {key}: {error}"))?;
            // `set_deserialize` handles the complete joined token before the
            // scalar deserializer consumes its prefix (Config.cpp:577-579).
            super::handle_legacy(&mut key, &mut wire);
            if key.is_empty() {
                continue;
            }
            value = decode(definition.kind, &wire)
                .map_err(|error| format!("invalid Orca option {key}: {error}"))?;
        }
        values.insert(key, value);
    }
    Ok(())
}

pub(crate) fn is_vector(kind: OptionValueKind) -> bool {
    match kind {
        OptionValueKind::Percents
        | OptionValueKind::PercentsNullable
        | OptionValueKind::Bools
        | OptionValueKind::BoolsNullable
        | OptionValueKind::Enums
        | OptionValueKind::EnumsNullable
        | OptionValueKind::Floats
        | OptionValueKind::FloatsNullable
        | OptionValueKind::FloatsOrPercents
        | OptionValueKind::IntsNullable
        | OptionValueKind::Ints
        | OptionValueKind::Strings
        | OptionValueKind::Points
        | OptionValueKind::PointsGroups => true,
        OptionValueKind::Float
        | OptionValueKind::FloatOrPercent
        | OptionValueKind::Percent
        | OptionValueKind::Int
        | OptionValueKind::Bool
        | OptionValueKind::Enum
        | OptionValueKind::String
        | OptionValueKind::Point => false,
    }
}

pub(crate) fn decode(kind: OptionValueKind, value: &str) -> Result<RawConfigValue, String> {
    decode_option(kind, value).map_err(|error| error.to_string())
}

fn decode_option(kind: OptionValueKind, value: &str) -> Result<RawConfigValue, wire::LexicalError> {
    let value = scalar::normalize(kind, value).map_err(wire::LexicalError::Invalid)?;
    if scalar::is_scalar(kind) {
        wire::validate_lexical(kind, &value)?;
    }
    let value = wire::decode(kind, &value)?;
    Ok(match value {
        WireValue::Scalar(value) => RawConfigValue::Text(value),
        WireValue::Sequence(values) => {
            RawConfigValue::List(values.into_iter().map(RawConfigValue::Text).collect())
        }
    })
}

fn decode_array(
    kind: OptionValueKind,
    values: &[RawConfigValue],
) -> Result<RawConfigValue, String> {
    let wire = encode_array(kind, values).map_err(str::to_owned)?;
    decode(kind, &wire)
}

pub(crate) fn is_string_array(values: &[RawConfigValue]) -> bool {
    values.iter().all(|value| match value {
        RawConfigValue::Text(_) => true,
        RawConfigValue::List(values) => is_string_array(values),
        _ => false,
    })
}

pub(crate) fn encode_array(
    kind: OptionValueKind,
    values: &[RawConfigValue],
) -> Result<String, &'static str> {
    let mut wire = String::new();
    let nested = matches!(values.first(), Some(RawConfigValue::List(_)));
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            wire.push(if nested || kind == OptionValueKind::PointsGroups {
                '#'
            } else if kind == OptionValueKind::Strings {
                ';'
            } else {
                ','
            });
        }
        match value {
            RawConfigValue::Text(value) if !nested => {
                if kind == OptionValueKind::Strings {
                    wire.push('"');
                    wire.push_str(&escape_scalar_string(value));
                    wire.push('"');
                } else {
                    wire.push_str(value);
                }
            }
            RawConfigValue::List(values) if nested => wire.push_str(&encode_array(kind, values)?),
            _ => return Err("inconsistent Orca JSON array element types"),
        }
    }
    Ok(wire)
}
