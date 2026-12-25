//! Decode `ConfigOption::serialize()`-form strings into typed JSON values.
//!
//! Mirrors `OrcaSlicer/src/libslic3r/Config.cpp` `ConfigOption*::deserialize`
//! element parsing so web consumers can render preset/3MF values into widgets
//! without reimplementing Orca's lexical rules. Nullable vector elements
//! decode `nil` to JSON `null`. Output is a JSON text buffer built directly —
//! value shapes are fixed per kind, so no dynamic `serde_json::Value`
//! intermediate is needed.

use serde::Deserialize;
use serde::de::value::{Error as ValueError, SeqDeserializer, StringDeserializer};

use super::config_types::{FloatOrPercent, Percent, Point2d, Point2dGroups};
use super::model_config_deserialize::wire::{WireValue, decode};
use super::registry::OptionValueKind;

mod prefix;

pub(crate) use prefix::cxx_int_prefix;
pub(super) use prefix::{
    FloatPrefixError, cxx_float_prefix_c_locale, point_vector_coordinate, trim_c_locale_whitespace,
};
use prefix::{cxx_float_prefix, decimal_int_prefix};
pub use prefix::{cxx_stof, scalar_float_prefix, scalar_int_prefix};

fn scalar<T>(value: &str) -> Result<T, String>
where
    T: for<'de> Deserialize<'de>,
{
    T::deserialize(StringDeserializer::<ValueError>::new(value.to_owned()))
        .map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub enum LexicalError {
    ScalarOverflow,
    Invalid(String),
    EmptyNumericElement,
    NonNullableNil(String),
}

impl std::fmt::Display for LexicalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ScalarOverflow => "Orca scalar numeric prefix overflows",
            Self::Invalid(message) | Self::NonNullableNil(message) => message,
            Self::EmptyNumericElement => "empty numeric vector element",
        })
    }
}

pub(crate) const INTEGER_NIL_SENTINEL: &str = "2147483647";

pub fn nil_sentinel_serialization_error(key: Option<&str>) -> String {
    match key {
        Some(key) => format!(
            "option {key} has an integer element equal to the nil sentinel; Native aborts serializing (Serializing NaN)"
        ),
        None => "integer vector element reaches the nil sentinel; Native aborts serializing (Serializing NaN)"
            .to_owned(),
    }
}

pub fn cli_int_vector_element(value: &str) -> Result<i32, String> {
    let token = int_vector_element(value, false).map_err(|error| error.to_string())?;
    token.parse::<i32>().map_err(|error| error.to_string())
}

/// Config.hpp:1116–1136 pushes the value written by `>> int` even on failbit.
/// An empty token never writes the local `int`; reject it before extraction.
/// `INT_MAX` is kept as the parsed `nil_value()` until serialization.
pub(crate) fn int_vector_element(value: &str, nullable: bool) -> Result<String, LexicalError> {
    let value = value.trim_matches(|c| matches!(c, ' ' | '\t'..='\r'));
    match value {
        "" => return Err(LexicalError::EmptyNumericElement),
        "nil" if nullable => return Ok("nil".to_owned()),
        "nil" => {
            return Err(LexicalError::NonNullableNil(
                "nil in a non-nullable Orca integer vector".to_owned(),
            ));
        }
        _ => {}
    }
    let number = decimal_int_prefix(value).map_or(0, |prefix| {
        prefix.parse::<i32>().unwrap_or_else(|_| {
            if prefix.starts_with('-') {
                i32::MIN
            } else {
                i32::MAX
            }
        })
    });
    if nullable && number == i32::MAX {
        Ok("nil".to_owned())
    } else {
        Ok(number.to_string())
    }
}

fn float_element(value: &str) -> f64 {
    cxx_float_prefix(value).0
}

fn float_element_c_locale(value: &str) -> f64 {
    cxx_float_prefix_c_locale(value).0
}

fn percent_vector_element(value: &str) -> f64 {
    cxx_float_prefix(value.trim_end_matches('%')).0
}

fn percent_vector_element_c_locale(value: &str) -> f64 {
    cxx_float_prefix_c_locale(value.trim_end_matches('%')).0
}

/// Scalar `ConfigOptionSingle` types return `!iss.fail()` — a failed
/// extraction reports `false` instead of silently storing `0`.
fn scalar_float(value: &str) -> Result<f64, String> {
    let (number, result) = cxx_float_prefix_c_locale(value);
    result
        .map(|()| number)
        .map_err(|_| format!("expected Orca float, got {value:?}"))
}

fn scalar_int(value: &str) -> Result<i32, String> {
    decimal_int_prefix(value.trim())
        .map(|prefix| prefix.parse::<i32>().unwrap_or(0))
        .ok_or_else(|| format!("expected Orca integer, got {value:?}"))
}

/// `ConfigOptionPercent::deserialize` accepts a trailing '%'.
fn scalar_percent(value: &str) -> Result<f64, String> {
    scalar_float(value.trim_end_matches('%'))
}

fn sequence<T>(elements: &[String]) -> Result<T, String>
where
    T: for<'de> Deserialize<'de>,
{
    T::deserialize(SeqDeserializer::<_, ValueError>::new(
        elements.iter().cloned(),
    ))
    .map_err(|error| error.to_string())
}

fn number(value: f64) -> String {
    // `Debug` on f64 always renders a fractional part or exponent, so the
    // emitted token reads as a JSON number either way.
    format!("{value:?}")
}

fn point_json(point: Point2d) -> String {
    format!("[{},{}]", number(point.x), number(point.y))
}

fn float_or_percent_json(value: FloatOrPercent) -> String {
    match value {
        FloatOrPercent::Float(value) => {
            format!("{{\"value\":{},\"percent\":false}}", number(value))
        }
        FloatOrPercent::Percent(Percent(value)) => {
            format!("{{\"value\":{},\"percent\":true}}", number(value))
        }
    }
}

fn float_or_percent_element(element: &str) -> String {
    let value = float_element_c_locale(element);
    if element.contains('%') {
        float_or_percent_json(FloatOrPercent::Percent(Percent(value)))
    } else {
        float_or_percent_json(FloatOrPercent::Float(value))
    }
}

fn string_json(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if (character as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

fn bool_element(value: &str) -> Result<&'static str, String> {
    // `ConfigOptionBool::deserialize` only accepts "0"/"1", trimming and
    // reading only the first comma-separated element of a scalar value.
    // `ConfigOptionBoolsTempl::deserialize_with_substitutions` applies the
    // same per-element rule; anything else fails, including "".
    let trimmed = value.split(',').next().unwrap_or_default().trim();
    match trimmed {
        "0" => Ok("false"),
        "1" => Ok("true"),
        _ => Err(format!("expected Orca boolean 0 or 1, got {value:?}")),
    }
}

fn join_elements<F>(elements: &[String], convert: F) -> Result<String, String>
where
    F: Fn(&str) -> Result<String, String>,
{
    let mut out = String::from("[");
    for (index, element) in elements.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&convert(element)?);
    }
    out.push(']');
    Ok(out)
}

fn nullable<F>(element: &str, convert: F) -> Result<String, String>
where
    F: Fn(&str) -> Result<String, String>,
{
    if element.trim() == "nil" {
        Ok("null".to_owned())
    } else {
        convert(element)
    }
}

/// Decodes `serialized` (a `ConfigOption::serialize()`-form value from a preset
/// or 3MF) into typed JSON text according to `kind`.
pub fn decode_config_value(kind: OptionValueKind, serialized: &str) -> Result<String, String> {
    let wire = decode(kind, serialized).map_err(|error| error.to_string())?;
    match (kind, wire) {
        (OptionValueKind::Bool, WireValue::Scalar(value)) => {
            bool_element(&value).map(str::to_owned)
        }
        (OptionValueKind::Int, WireValue::Scalar(value)) => {
            scalar_int(&value).map(|v| v.to_string())
        }
        (OptionValueKind::Float, WireValue::Scalar(value)) => scalar_float(&value).map(number),
        (OptionValueKind::Percent, WireValue::Scalar(value)) => scalar_percent(&value).map(number),
        (OptionValueKind::FloatOrPercent, WireValue::Scalar(value)) => {
            // `ConfigOptionFloatOrPercent::deserialize` streams a double
            // prefix and flags percent when the whole input contains '%'.
            scalar_float(&value).map(|v| {
                if value.contains('%') {
                    float_or_percent_json(FloatOrPercent::Percent(Percent(v)))
                } else {
                    float_or_percent_json(FloatOrPercent::Float(v))
                }
            })
        }
        (OptionValueKind::Enum, WireValue::Scalar(value))
        | (OptionValueKind::String, WireValue::Scalar(value)) => Ok(string_json(&value)),
        (OptionValueKind::Point, WireValue::Scalar(value)) => {
            scalar::<Point2d>(&value).map(point_json)
        }
        (OptionValueKind::Bools, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                bool_element(element).map(str::to_owned)
            })
        }
        (OptionValueKind::BoolsNullable, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                nullable(element, |e| bool_element(e).map(str::to_owned))
            })
        }
        (OptionValueKind::Ints, WireValue::Sequence(elements)) => {
            Ok(format!("[{}]", elements.join(",")))
        }
        (OptionValueKind::IntsNullable, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| nullable(element, |e| Ok(e.to_owned())))
        }
        (OptionValueKind::FloatsOrPercents, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                // PrintConfig.cpp constructs all coFloatsOrPercents options as
                // ConfigOptionFloatsOrPercentsNullable (Config.hpp:1456-1479).
                nullable(element, |e| Ok(float_or_percent_element(e)))
            })
        }
        (OptionValueKind::Floats, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                Ok(number(float_element_c_locale(element)))
            })
        }
        (OptionValueKind::Percents, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                Ok(number(percent_vector_element_c_locale(element)))
            })
        }
        (OptionValueKind::FloatsNullable, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                nullable(element, |e| Ok(number(float_element(e))))
            })
        }
        (OptionValueKind::PercentsNullable, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                nullable(element, |e| Ok(number(percent_vector_element(e))))
            })
        }
        (OptionValueKind::Enums, WireValue::Sequence(elements))
        | (OptionValueKind::Strings, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| Ok(string_json(element)))
        }
        (OptionValueKind::EnumsNullable, WireValue::Sequence(elements)) => {
            join_elements(&elements, |element| {
                nullable(element, |e| Ok(string_json(e)))
            })
        }
        (OptionValueKind::Points, WireValue::Sequence(elements)) => {
            // `ConfigOptionPoints::deserialize` splits elements on ',',
            // each element on 'x', and extracts coordinates with
            // `istringstream >> double` (missing coordinate -> 0).
            join_elements(&elements, |element| {
                let mut coordinates = element.split('x');
                let x = point_vector_coordinate(coordinates.next().unwrap_or_default());
                let y = coordinates
                    .next()
                    .map(point_vector_coordinate)
                    .unwrap_or(0.0);
                Ok(format!("[{},{}]", number(x), number(y)))
            })
        }
        (OptionValueKind::PointsGroups, WireValue::Sequence(elements)) => {
            sequence::<Point2dGroups>(&elements).map(|groups| {
                let rendered = groups
                    .0
                    .into_iter()
                    .map(|group| {
                        format!(
                            "[{}]",
                            group
                                .into_iter()
                                .map(point_json)
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!("[{rendered}]")
            })
        }
        (kind, wire) => Err(format!("decode shape mismatch for {kind:?}: {wire:?}")),
    }
}

/// Resolves `key` in the option registry and decodes `serialized` into typed
/// JSON text. Unknown keys error.
pub fn decode_config_value_by_key(key: &str, serialized: &str) -> Result<String, String> {
    use super::registry::option_definition;
    let definition =
        option_definition(key).ok_or_else(|| format!("unknown config option key {key:?}"))?;
    decode_config_value(definition.kind, serialized)
}
