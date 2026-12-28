//! `bbs_3mf.cpp:519-566,637-663`: literal Expat attribute readers and 3MF
//! transform parser, plus the property_tree stream rules used by the
//! sidecar XML readers (`stream_translator`).

use serde::{Deserialize, Deserializer};

use crate::Transform3d;

use super::numeric::{atof, atoi};

pub(crate) fn attribute_string(value: Option<&str>) -> String {
    value.unwrap_or_default().to_owned()
}

pub(crate) fn attribute_float(value: Option<&str>) -> f32 {
    let Some(text) = value else {
        return 0.0;
    };
    prefix_float(text).unwrap_or(0.0)
}

fn prefix_float(text: &str) -> Option<f32> {
    let bytes = text.as_bytes();
    let mut index = 0;
    let negative = if bytes.first() == Some(&b'-') {
        index = 1;
        true
    } else {
        false
    };
    let rest = &text[index..];
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("nan") {
        return Some(f32::NAN);
    }
    if lower.starts_with("inf") {
        return Some(if negative {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        });
    }
    let mut end = index;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let integer_digits = end - index;
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        let fraction_start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if integer_digits == 0 && end == fraction_start {
            return None;
        }
    } else if integer_digits == 0 {
        return None;
    }
    if bytes
        .get(end)
        .is_some_and(|byte| *byte == b'e' || *byte == b'E')
    {
        let mut cursor = end + 1;
        if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
            cursor += 1;
        }
        let exponent_start = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
        }
        if cursor != exponent_start {
            end = cursor;
        }
    }
    text[..end].parse().ok()
}

pub(crate) fn attribute_int(value: Option<&str>) -> i32 {
    let Some(text) = value else {
        return 0;
    };
    let bytes = text.as_bytes();
    let (negative, start) = match bytes.first() {
        Some(b'-') => (true, 1),
        Some(b'+') => (false, 1),
        _ => (false, 0),
    };
    let mut end = start;
    let mut value: i32 = 0;
    while let Some(digit) = bytes.get(end).filter(|byte| byte.is_ascii_digit()) {
        let digit = i32::from(*digit - b'0');
        let next = if negative {
            value
                .checked_mul(10)
                .and_then(|value| value.checked_sub(digit))
        } else {
            value
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit))
        };
        let Some(next) = next else {
            break;
        };
        value = next;
        end += 1;
    }
    if end == start { 0 } else { value }
}

pub(crate) fn attribute_bool(value: Option<&str>) -> bool {
    value.is_none_or(|text| atoi(text) != 0)
}

pub(crate) fn transform_from_3mf_specs_string(value: &str) -> Transform3d {
    let Some(values) = parse_specs_tokens::<12>(value) else {
        return Transform3d::IDENTITY;
    };
    Transform3d::from_3mf_values(values)
}

pub(crate) fn offset_from_3mf_specs_string(value: &str) -> [f64; 3] {
    parse_specs_tokens::<3>(value).unwrap_or([0.0; 3])
}

fn parse_specs_tokens<const N: usize>(value: &str) -> Option<[f64; N]> {
    if value.is_empty() {
        return None;
    }
    let mut collapsed = String::with_capacity(value.len());
    let mut previous_space = false;
    for character in value.chars() {
        if character == ' ' {
            if !previous_space {
                collapsed.push(' ');
            }
            previous_space = true;
        } else {
            collapsed.push(character);
            previous_space = false;
        }
    }
    let tokens: Vec<&str> = collapsed.split(' ').collect();
    if tokens.len() != N {
        return None;
    }
    Some(std::array::from_fn(|index| atof(tokens[index])))
}

pub(crate) fn ptree_i32(value: &str) -> Result<i32, String> {
    trim_stream(value)
        .parse::<i32>()
        .map_err(|error| error.to_string())
}

pub(crate) fn ptree_u64(value: &str) -> Result<u64, String> {
    let text = trim_stream(value);
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("invalid unsigned value {value:?}"));
    }
    let magnitude = digits.parse::<u128>().map_err(|error| error.to_string())?;
    if magnitude > u128::from(u64::MAX) {
        return Err(format!("unsigned overflow {value:?}"));
    }
    Ok(if negative {
        0u64.wrapping_sub(magnitude as u64)
    } else {
        magnitude as u64
    })
}

pub(crate) fn ptree_f32(value: &str) -> Result<f32, String> {
    let value = trim_stream(value)
        .parse::<f32>()
        .map_err(|error| error.to_string())?;
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "non-finite value".to_owned())
}

pub(crate) fn ptree_f64(value: &str) -> Result<f64, String> {
    let value = trim_stream(value)
        .parse::<f64>()
        .map_err(|error| error.to_string())?;
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "non-finite value".to_owned())
}

fn trim_stream(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\x0B', '\x0C', '\r'])
}

pub(crate) fn deserialize_string<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    let text = String::deserialize(deserializer)?;
    Ok(attribute_string(Some(&text)))
}

pub(crate) fn deserialize_i32<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let text = String::deserialize(deserializer)?;
    Ok(attribute_int(Some(&text)))
}

pub(crate) fn deserialize_u32<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let text = String::deserialize(deserializer)?;
    Ok(attribute_int(Some(&text)) as u32)
}

pub(crate) fn deserialize_f32<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    let text = String::deserialize(deserializer)?;
    Ok(attribute_float(Some(&text)))
}

pub(crate) fn deserialize_bool<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<bool, D::Error> {
    let text = String::deserialize(deserializer)?;
    Ok(attribute_bool(Some(&text)))
}

pub(crate) fn deserialize_optional_bool_text<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let text = String::deserialize(deserializer)?;
    Ok(Some(
        if attribute_bool(Some(&text)) {
            "1"
        } else {
            "0"
        }
        .to_owned(),
    ))
}
