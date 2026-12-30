use std::borrow::Cow;

use super::{
    EmbeddedLoadError, OptionDefinition, OptionValueKind, RawConfigValue, decode, encode_array,
    is_string_array, looks_like_enum, option_metadata, scalar_token, wire,
};

pub(super) fn interrupted_numeric_value(
    definition: &OptionDefinition,
    value: &RawConfigValue,
) -> Result<Option<RawConfigValue>, EmbeddedLoadError> {
    use OptionValueKind as Kind;
    let kind = definition.kind;
    if !matches!(
        kind,
        Kind::Float | Kind::FloatOrPercent | Kind::Percent | Kind::Int
    ) {
        return Ok(None);
    }
    let token = match value {
        RawConfigValue::Text(text) => Cow::Borrowed(text.as_str()),
        RawConfigValue::List(items) if is_string_array(items) => Cow::Owned(
            encode_array(kind, items)
                .map_err(|error| EmbeddedLoadError::Parse(error.to_owned()))?,
        ),
        _ => return Ok(None),
    };
    if token.contains('%')
        && crate::options::legacy::erases_percentage_for_absolute_keys(definition.key)
    {
        return Ok(None);
    }
    // Config.cpp:665,1725–1745 creates the option before extraction.
    // Its default prevents a later system preset from filling this key.
    if scalar_token(kind, &token).is_ok_and(|s| wire::validate_lexical(kind, &s).is_ok()) {
        return Ok(None);
    }
    decode(kind, definition.default_wire_value)
        .map(Some)
        .map_err(EmbeddedLoadError::Parse)
}

/// Vector deserializers push each good token before a later bad token returns
/// or throws (`Config.hpp:932-958,1116-1136,1153-1159,2016-2043,2267-2289`).
/// Keep that prefix and stop the key loop; an empty prefix means the first
/// token failed.
pub(super) fn interrupted_vector_value(
    definition: &OptionDefinition,
    value: &RawConfigValue,
) -> Result<Option<RawConfigValue>, EmbeddedLoadError> {
    use OptionValueKind as Kind;
    let kind = definition.kind;
    if !matches!(
        kind,
        Kind::Bools
            | Kind::BoolsNullable
            | Kind::Enums
            | Kind::Floats
            | Kind::FloatsNullable
            | Kind::Percents
            | Kind::PercentsNullable
            | Kind::Ints
            | Kind::IntsNullable
            | Kind::Strings
    ) {
        return Ok(None);
    }
    let wire = match value {
        RawConfigValue::Text(text) => Cow::Borrowed(text.as_str()),
        RawConfigValue::List(items) if is_string_array(items) => Cow::Owned(
            encode_array(kind, items)
                .map_err(|error| EmbeddedLoadError::Parse(error.to_owned()))?,
        ),
        _ => return Ok(None),
    };
    if kind == Kind::Strings {
        let (prefix, error) = wire::decode_string_vector_prefix(&wire);
        return Ok(error.map(|_| {
            RawConfigValue::List(prefix.into_iter().map(RawConfigValue::Text).collect())
        }));
    }
    if kind == Kind::Enums {
        return Ok(interrupted_nonnullable_enum_vector(definition, &wire));
    }
    let nullable = matches!(
        kind,
        Kind::BoolsNullable | Kind::FloatsNullable | Kind::PercentsNullable | Kind::IntsNullable
    );
    let mut prefix = Vec::new();
    for token in wire.split_terminator(',').map(str::trim) {
        if push_vector_token(definition.key, kind, token, nullable, &mut prefix)? {
            return Ok(Some(RawConfigValue::List(prefix)));
        }
    }
    Ok(None)
}

fn push_vector_token(
    key: &str,
    kind: OptionValueKind,
    token: &str,
    nullable: bool,
    prefix: &mut Vec<RawConfigValue>,
) -> Result<bool, EmbeddedLoadError> {
    use OptionValueKind as Kind;
    match kind {
        Kind::Bools | Kind::BoolsNullable => {
            if token == "nil" {
                if !nullable {
                    return Ok(true);
                }
            } else if !(matches!(token, "0" | "1") || looks_like_enum(token)) {
                return Ok(true);
            }
            prefix.push(RawConfigValue::Text(token.to_owned()));
            Ok(false)
        }
        Kind::Floats
        | Kind::FloatsNullable
        | Kind::Percents
        | Kind::PercentsNullable
        | Kind::Ints
        | Kind::IntsNullable => {
            if token.is_empty() {
                return Err(EmbeddedLoadError::Refusal(format!(
                    "option {key} has an empty numeric element; Native reads an uninitialized value (undefined behaviour)"
                )));
            }
            if token == "nil" {
                if !nullable {
                    return Ok(true);
                }
                prefix.push(RawConfigValue::Text("nil".to_owned()));
                return Ok(false);
            }
            let value = match kind {
                Kind::Floats | Kind::FloatsNullable => {
                    wire::decode_numeric_vector_element(token, false, nullable)
                }
                Kind::Percents | Kind::PercentsNullable => {
                    wire::decode_numeric_vector_element(token, true, nullable)
                }
                Kind::Ints | Kind::IntsNullable => {
                    crate::options::decode::int_vector_element(token, nullable)
                }
                _ => unreachable!("numeric vector kind matched above"),
            }
            .map_err(|error| EmbeddedLoadError::Parse(error.to_string()))?;
            prefix.push(RawConfigValue::Text(value));
            Ok(false)
        }
        _ => Ok(false),
    }
}

// `Config.hpp:2267-2289`: `ConfigOptionEnumsGenericTempl<false>::deserialize`
// returns false on the first unknown enum (allowing substitution) and throws
// `ConfigurationError` on `"nil"`, retaining every valid token pushed before it.
fn interrupted_nonnullable_enum_vector(
    definition: &OptionDefinition,
    wire: &str,
) -> Option<RawConfigValue> {
    let type_keys = definition
        .enum_type_keys
        .or_else(|| option_metadata(definition.key).map(|metadata| metadata.enum_values))?;
    let mut prefix = Vec::new();
    for token in wire.split_terminator(',').map(str::trim) {
        if token == "nil" {
            return Some(RawConfigValue::List(prefix));
        }
        if !type_keys.contains(&token) {
            return None;
        }
        prefix.push(RawConfigValue::Text(token.to_owned()));
    }
    None
}

pub(super) fn interrupted_floats_or_percents_value(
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
