use std::{collections::BTreeMap, fmt, iter::Peekable, str::Chars};

use serde::de::{
    DeserializeOwned,
    value::{Error as ValueError, SeqDeserializer, StrDeserializer},
};

use super::super::{
    FloatOrPercent, Nullable, OrcaBool, OrcaBools, OrcaFloat, OrcaFloats, OrcaInt, OrcaInts,
    OrcaPercents, OrcaString, OrcaStrings, Percent, Point2d, Point2dGroups, Point2dList,
    decode::{FloatPrefixError, cxx_float_prefix_c_locale, trim_c_locale_whitespace},
};
use super::OptionValueKind;
use crate::project::raw_settings::RawConfigValue;

#[derive(Debug)]
pub(crate) enum WireValue {
    Scalar(String),
    Sequence(Vec<String>),
}

pub(crate) fn decode(kind: OptionValueKind, value: &str) -> Result<WireValue, String> {
    match kind {
        OptionValueKind::String => decode_scalar_string(value).map(WireValue::Scalar),
        OptionValueKind::Strings => decode_string_vector(value).map(WireValue::Sequence),
        OptionValueKind::Point => Ok(WireValue::Scalar(value.to_owned())),
        OptionValueKind::Points => Ok(WireValue::Sequence(
            value.split_terminator(',').map(str::to_owned).collect(),
        )),
        OptionValueKind::PointsGroups => Ok(WireValue::Sequence(split_groups(value))),
        OptionValueKind::Floats
        | OptionValueKind::FloatsNullable
        | OptionValueKind::Percents
        | OptionValueKind::PercentsNullable => decode_numeric_vector(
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
        OptionValueKind::FloatsOrPercents => {
            decode_float_or_percent_vector(value).map(WireValue::Sequence)
        }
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
) -> Result<String, String> {
    let element = trim_c_locale_whitespace(element);
    if element == "nil" {
        return nullable
            .then(|| element.to_owned())
            .ok_or_else(|| "nil value for non-nullable vector".to_owned());
    }
    if element.is_empty() {
        return Err("empty numeric vector element".to_owned());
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
            | OptionValueKind::Int => {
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
    let WireValue::Sequence(values) = decode(kind, value)? else {
        unreachable!("sequence kind decoded as scalar")
    };
    T::deserialize(SeqDeserializer::<_, ValueError>::new(values.into_iter()))
        .map(drop)
        .map_err(|error| error.to_string())
}

pub(crate) enum LexicalError {
    ScalarOverflow,
    Invalid(String),
}

impl fmt::Display for LexicalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ScalarOverflow => "Orca scalar numeric prefix overflows",
            Self::Invalid(message) => message,
        })
    }
}

fn validate_float_prefix(value: &str, message: &str) -> Result<(), LexicalError> {
    cxx_float_prefix_c_locale(value)
        .1
        .map_err(|error| match error {
            FloatPrefixError::Overflow => LexicalError::ScalarOverflow,
            FloatPrefixError::Malformed => LexicalError::Invalid(message.to_owned()),
        })
}

pub(crate) fn validate_lexical(kind: OptionValueKind, value: &str) -> Result<(), LexicalError> {
    match kind {
        OptionValueKind::Float => return validate_float_prefix(value, "invalid Orca float"),
        OptionValueKind::FloatOrPercent => {
            return validate_float_prefix(value, "invalid Orca float or percentage");
        }
        OptionValueKind::Percent => {
            return validate_float_prefix(value, "invalid Orca percentage");
        }
        OptionValueKind::Percents => deserialize_sequence::<OrcaPercents>(kind, value),
        OptionValueKind::PercentsNullable => {
            deserialize_sequence::<Vec<Nullable<Percent>>>(kind, value)
        }
        OptionValueKind::Int => deserialize_scalar::<OrcaInt>(value),
        OptionValueKind::Bool => deserialize_scalar::<OrcaBool>(value),
        OptionValueKind::Bools => deserialize_sequence::<OrcaBools>(kind, value),
        OptionValueKind::BoolsNullable => {
            deserialize_sequence::<Vec<Nullable<OrcaBool>>>(kind, value)
        }
        OptionValueKind::Enum => Ok(()),
        OptionValueKind::Enums => Ok(()),
        OptionValueKind::EnumsNullable => Ok(()),
        OptionValueKind::Floats => deserialize_sequence::<OrcaFloats>(kind, value),
        OptionValueKind::FloatsOrPercents => {
            deserialize_sequence::<Vec<FloatOrPercent>>(kind, value)
        }
        OptionValueKind::FloatsNullable => {
            deserialize_sequence::<Vec<Nullable<OrcaFloat>>>(kind, value)
        }
        OptionValueKind::IntsNullable => {
            deserialize_sequence::<Vec<Nullable<OrcaInt>>>(kind, value)
        }
        OptionValueKind::Ints => deserialize_sequence::<OrcaInts>(kind, value),
        OptionValueKind::Strings => deserialize_sequence::<OrcaStrings>(kind, value),
        OptionValueKind::String => decode_scalar_string(value)
            .and_then(|decoded| deserialize_scalar::<OrcaString>(&decoded)),
        OptionValueKind::Point => deserialize_scalar::<Point2d>(value),
        OptionValueKind::Points => deserialize_sequence::<Point2dList>(kind, value),
        OptionValueKind::PointsGroups => deserialize_sequence::<Point2dGroups>(kind, value),
    }
    .map_err(LexicalError::Invalid)
}
