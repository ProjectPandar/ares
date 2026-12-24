//! Numeric-prefix scanners behind `istringstream` extraction in `Config.hpp` deserialize impls.

/// `istringstream >> double` (`Config.hpp:844-858,932-958`): a complete
/// numeric prefix leaves suffix text; a digitless exponent fails.
pub(super) fn cxx_float_prefix(value: &str) -> (f64, bool) {
    let (number, extracted, _) = cxx_float_prefix_untrimmed(value.trim());
    (number, extracted)
}

/// Longest numeric prefix of a scalar CLI operand, or `None` when stream
/// extraction would fail (no digits, digitless exponent, or overflow).
pub fn scalar_float_prefix(operand: &str) -> Option<String> {
    let trimmed = trim_c_locale_whitespace(operand);
    let (number, extracted, end) = cxx_float_prefix_untrimmed(trimmed);
    (extracted && number.is_finite()).then(|| trimmed[..end].to_owned())
}

/// C++ `std::stof`: parse a leading C-locale float prefix as an `f32`.
pub fn cxx_stof(operand: &str) -> Option<f32> {
    let prefix = scalar_float_prefix(operand)?;
    prefix.parse::<f32>().ok().filter(|value| value.is_finite())
}

/// `istringstream >> int` (`Config.hpp:1040-1050`): in-range decimal prefix or `None`.
pub fn scalar_int_prefix(operand: &str) -> Option<String> {
    let prefix = decimal_int_prefix(trim_c_locale_whitespace(operand))?;
    prefix.parse::<i32>().ok().map(|_| prefix.to_owned())
}

/// `istringstream >> int` (`Config.hpp:1030-1052`): leading C-locale whitespace
/// and a signed decimal prefix; overflow or no digits fails.
pub(crate) fn cxx_int_prefix(operand: &str) -> Result<i32, String> {
    let prefix = decimal_int_prefix(trim_c_locale_whitespace(operand))
        .ok_or_else(|| "invalid digit found in string".to_owned())?;
    prefix.parse::<i32>().map_err(|error| error.to_string())
}

pub(in crate::options) enum FloatPrefixError {
    Malformed,
    Overflow,
}

pub(in crate::options) fn cxx_float_prefix_c_locale(
    value: &str,
) -> (f64, Result<(), FloatPrefixError>) {
    let (number, extracted, _) = cxx_float_prefix_untrimmed(trim_c_locale_whitespace(value));
    if number.is_infinite() {
        // num_get sets failbit but still writes the finite bound.
        (f64::MAX.copysign(number), Err(FloatPrefixError::Overflow))
    } else if !extracted {
        (number, Err(FloatPrefixError::Malformed))
    } else {
        (number, Ok(()))
    }
}

fn cxx_float_prefix_untrimmed(value: &str) -> (f64, bool, usize) {
    let bytes = value.as_bytes();
    let mut end = 0;
    let mut seen_digit = false;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
        seen_digit = true;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
            seen_digit = true;
        }
    }
    if seen_digit && end < bytes.len() && matches!(bytes[end], b'e' | b'E') {
        let mut cursor = end + 1;
        if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
            cursor += 1;
        }
        let exponent_start = cursor;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == exponent_start {
            return (0.0, false, 0);
        }
        end = cursor;
    }
    if !seen_digit {
        return (0.0, false, 0);
    }
    (value[..end].parse::<f64>().unwrap_or(0.0), true, end)
}

pub(in crate::options) fn trim_c_locale_whitespace(value: &str) -> &str {
    value.trim_matches(|character| matches!(character, ' ' | '\t'..='\r'))
}

pub(in crate::options) fn point_vector_coordinate(value: &str) -> f64 {
    cxx_float_prefix_untrimmed(trim_c_locale_whitespace(value)).0
}

pub(super) fn decimal_int_prefix(value: &str) -> Option<&str> {
    let bytes = value.as_bytes();
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let digits = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    (end != digits).then(|| &value[..end])
}
