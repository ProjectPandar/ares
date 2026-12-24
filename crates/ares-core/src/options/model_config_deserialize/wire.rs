use std::{collections::BTreeMap, iter::Peekable, str::Chars};

use serde::de::{
    DeserializeOwned,
    value::{Error as ValueError, SeqDeserializer, StrDeserializer},
};

pub(crate) use super::super::decode::LexicalError;
use super::super::decode::{FloatPrefixError, cxx_float_prefix_c_locale, trim_c_locale_whitespace};
mod errors;
use super::OptionValueKind;
use crate::project::raw_settings::RawConfigValue;
pub(crate) use errors::validate_lexical;

#[derive(Debug)]
pub(crate) enum WireValue {
    Scalar(String),
    Sequence(Vec<String>),
}

pub(crate) fn decode(kind: OptionValueKind, value: &str) -> Result<WireValue, LexicalError> {
    match kind {
        OptionValueKind::String => decode_scalar_string(value)
            .map(WireValue::Scalar)
            .map_err(LexicalError::Invalid),
        OptionValueKind::Strings => decode_string_vector(value)
            .map(WireValue::Sequence)
            .map_err(LexicalError::Invalid),
        OptionValueKind::Point => Ok(WireValue::Scalar(value.to_owned())),
        OptionValueKind::Points => Ok(WireValue::Sequence(
            value.split_terminator(',').map(str::to_owned).collect(),
        )),
        OptionValueKind::PointsGroups => Ok(WireValue::Sequence(split_groups(value))),
        OptionValueKind::Floats
        | OptionValueKind::FloatsNullable
        | OptionValueKind::Percents
        | OptionValueKind::PercentsNullable => decode_numeric_vector_typed(
            value,
            matches!(
                kind,
                OptionValueKind::Percents | OptionValueKind::PercentsNullable
            ),
            matches!(
                kind,
                OptionValueKind::FloatsNullable | OptionValueKind::PercentsNullable
            ),
        )
        .map(WireValue::Sequence),
        OptionValueKind::Ints | OptionValueKind::IntsNullable => value
            .split_terminator(',')
            .map(|item| {
                super::super::decode::int_vector_element(
                    item,
                    kind == OptionValueKind::IntsNullable,
                )
            })
            .collect::<Result<_, _>>()
            .map(WireValue::Sequence),
        OptionValueKind::FloatsOrPercents => decode_float_or_percent_vector(value)
            .map(WireValue::Sequence)
            .map_err(LexicalError::Invalid),
        OptionValueKind::Bools
        | OptionValueKind::BoolsNullable
        | OptionValueKind::Enums
        | OptionValueKind::EnumsNullable => Ok(WireValue::Sequence(split_existing_flat(value))),
        OptionValueKind::Float
        | OptionValueKind::FloatOrPercent
        | OptionValueKind::Percent
        | OptionValueKind::Int
        | OptionValueKind::Bool
        | OptionValueKind::Enum => Ok(WireValue::Scalar(value.to_owned())),
    }
}

/// Decodes a comma-separated Orca float-or-percent vector into wire elements.
pub fn decode_float_or_percent_vector(value: &str) -> Result<Vec<String>, String> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    value
        .split_terminator(',')
        .map(float_or_percent_vector_element)
        .collect()
}

fn float_or_percent_vector_element(value: &str) -> Result<String, String> {
    let value = trim_c_locale_whitespace(value);
    match value {
        "" => return Err("empty Orca float-or-percent vector element".to_owned()),
        "nil" => return Ok(value.to_owned()),
        _ => {}
    }
    // Config.hpp:1457–1478 retains the extracted value even on failbit.
    let mut element = cxx_float_prefix_c_locale(value).0.to_string();
    if value.contains('%') {
        element.push('%');
    }
    Ok(element)
}

/// Decodes the shared `ConfigOptionFloatsTempl` intake used by concrete
/// float and percent vector kinds. `Config.hpp:932-958` extracts a numeric
/// prefix and ignores trailing text; percent vectors canonicalize every
/// concrete element with `%` in their serializer.
pub fn decode_numeric_vector(
    value: &str,
    percent: bool,
    nullable: bool,
) -> Result<Vec<String>, String> {
    decode_numeric_vector_typed(value, percent, nullable).map_err(|error| error.to_string())
}

fn decode_numeric_vector_typed(
    value: &str,
    percent: bool,
    nullable: bool,
) -> Result<Vec<String>, LexicalError> {
    if value.is_empty() {
        return Ok(vec!["0".to_owned()]);
    }
    value
        .split_terminator(',')
        .map(|element| decode_numeric_vector_element(element, percent, nullable))
        .collect()
}

/// One `ConfigOptionFloatsTempl` element (`Config.hpp:932-958`).
pub(crate) fn decode_numeric_vector_element(
    element: &str,
    percent: bool,
    nullable: bool,
) -> Result<String, LexicalError> {
    let element = trim_c_locale_whitespace(element);
    if element == "nil" {
        return if nullable {
            Ok(element.to_owned())
        } else {
            Err(LexicalError::NonNullableNil(
                "nil value for non-nullable vector".to_owned(),
            ))
        };
    }
    if element.is_empty() {
        return Err(LexicalError::EmptyNumericElement);
    }
    let number = match cxx_float_prefix_c_locale(element) {
        // Config.hpp:951–954: a nonempty failed extraction stores
        // num_get's zero result; only empty fields are checked by the caller.
        (number, Err(FloatPrefixError::Malformed)) => number,
        (number, _) => number,
    };
    let mut normalized = number.to_string();
    if percent {
        normalized.push('%');
    }
    Ok(normalized)
}

pub(crate) fn saturate_vector_element(element: &str) -> Option<String> {
    let (number, status) = cxx_float_prefix_c_locale(element);
    if !matches!(status, Err(FloatPrefixError::Overflow)) {
        return None;
    }
    // Config.hpp:941–953 retains the bound on failbit, including for nullable percents.
    let suffix = if element.contains('%') { "%" } else { "" };
    Some(format!("{number}{suffix}"))
}

fn split_existing_flat(value: &str) -> Vec<String> {
    value
        .split_terminator(',')
        .map(str::trim)
        .map(str::to_owned)
        .collect()
}

fn split_groups(value: &str) -> Vec<String> {
    value
        .split_terminator('#')
        .map(str::trim)
        .map(str::to_owned)
        .collect()
}

/// Decode scalar `coString` text fields once when a JSON preset document is
/// loaded (`Config.cpp:983-990`, `Config.hpp:1177-1181`), after the legacy
/// probe of `set_deserialize_nothrow` (`Config.cpp:596-617`).
pub(crate) fn decode_document_scalar_strings(
    fields: &mut BTreeMap<String, RawConfigValue>,
) -> Result<(), String> {
    decode_document_scalars(fields, false)
}

/// Decode as above and also reject scalar numbers `set_deserialize` refuses,
/// naming the first bad key in document order. The typed preset loader reports
/// those itself.
pub(crate) fn validate_document_scalars(
    fields: &mut BTreeMap<String, RawConfigValue>,
) -> Result<(), String> {
    decode_document_scalars(fields, true)
}

fn decode_document_scalars(
    fields: &mut BTreeMap<String, RawConfigValue>,
    numbers: bool,
) -> Result<(), String> {
    for (key, value) in fields {
        let RawConfigValue::Text(text) = value else {
            continue;
        };
        let mut target_key = key.clone();
        let mut target_text = text.clone();
        crate::options::legacy::handle_legacy(&mut target_key, &mut target_text);
        if target_key.is_empty() {
            continue;
        }
        let Some(definition) = crate::options::registry::option_definition(&target_key) else {
            continue;
        };
        match definition.kind {
            OptionValueKind::String => {
                *text = decode_scalar_string(&target_text).map_err(|_| {
                    format!("Invalid value provided for parameter {key}: {target_text}")
                })?;
            }
            OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
                if numbers =>
            {
                crate::options::json_deserialize::validate_scalar_number(
                    definition.kind,
                    &target_text,
                )
                .map_err(|_| {
                    format!("Invalid value provided for parameter {key}: {target_text}")
                })?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn decode_scalar_string(value: &str) -> Result<String, String> {
    let mut input = value.chars();
    let mut output = String::with_capacity(value.len());
    while let Some(character) = input.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        output.push(unescape_character(
            input
                .next()
                .ok_or_else(|| "trailing escape in Orca string".to_owned())?,
        ));
    }
    Ok(output)
}

pub(crate) fn decode_string_vector(value: &str) -> Result<Vec<String>, String> {
    let (output, error) = decode_string_vector_prefix(value);
    error.map_or(Ok(output), Err)
}

/// `unescape_strings_cstyle` pushes each completed string before a later
/// malformed token returns false; return that prefix with the error.
pub(crate) fn decode_string_vector_prefix(value: &str) -> (Vec<String>, Option<String>) {
    if value.is_empty() {
        return (Vec::new(), None);
    }
    let mut input = value.chars().peekable();
    let mut output = Vec::new();
    loop {
        while matches!(input.peek(), Some(' ' | '\t')) {
            input.next();
        }
        let Some(&first) = input.peek() else {
            return (output, None);
        };
        let item = if first == '"' {
            input.next();
            match read_quoted_string(&mut input) {
                Ok(item) => item,
                Err(error) => return (output, Some(error)),
            }
        } else {
            read_unquoted_string(&mut input)
        };
        output.push(item);

        if first == '"' {
            while matches!(input.peek(), Some(' ' | '\t')) {
                input.next();
            }
        }
        match input.next() {
            None => return (output, None),
            Some(';') if input.peek().is_none() => {
                output.push(String::new());
                return (output, None);
            }
            Some(';') => {}
            Some(_) => {
                return (
                    output,
                    Some("expected semicolon after quoted Orca string".to_owned()),
                );
            }
        }
    }
}

fn read_quoted_string(input: &mut Peekable<Chars<'_>>) -> Result<String, String> {
    let mut output = String::new();
    loop {
        match input.next() {
            Some('"') => return Ok(output),
            Some('\\') => {
                output.push(unescape_character(input.next().ok_or_else(|| {
                    "trailing escape in quoted Orca string".to_owned()
                })?))
            }
            Some(character) => output.push(character),
            None => return Err("unterminated quoted Orca string".to_owned()),
        }
    }
}

fn read_unquoted_string(input: &mut Peekable<Chars<'_>>) -> String {
    let mut output = String::new();
    while input.peek().is_some_and(|character| *character != ';') {
        output.push(input.next().unwrap());
    }
    output
}

fn unescape_character(character: char) -> char {
    match character {
        'r' => '\r',
        'n' => '\n',
        other => other,
    }
}

pub(crate) fn deserialize_scalar<T>(value: &str) -> Result<(), String>
where
    T: DeserializeOwned,
{
    T::deserialize(StrDeserializer::<ValueError>::new(value))
        .map(drop)
        .map_err(|error| error.to_string())
}

pub(crate) fn deserialize_sequence<T>(kind: OptionValueKind, value: &str) -> Result<(), String>
where
    T: DeserializeOwned,
{
    let WireValue::Sequence(values) = decode(kind, value).map_err(|error| error.to_string())?
    else {
        unreachable!("sequence kind decoded as scalar")
    };
    T::deserialize(SeqDeserializer::<_, ValueError>::new(values.into_iter()))
        .map(drop)
        .map_err(|error| error.to_string())
}

