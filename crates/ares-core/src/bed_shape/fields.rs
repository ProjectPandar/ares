//! `PointCtrl` (`Field.cpp:2840-2935`) and `TextCtrl` coFloat (`Field.cpp:475-563`)
//! formatting and parsing for the bed shape dialog's two number fields.

use super::BedShapeFieldError;

pub(super) const RECT_SIZE_MIN: f64 = 0.0;
pub(super) const RECT_SIZE_MAX: f64 = 214700.0;
pub(super) const RECT_ORIGIN_MIN: f64 = -107350.0;
pub(super) const RECT_ORIGIN_MAX: f64 = 107350.0;
const FLOAT_LIMIT: f64 = f32::MAX as f64;

/// `PointCtrl::set_value` (`Field.cpp:2868-2879`): whole values use `%i`,
/// others two decimal digits through `wxNumberFormatter::ToString(..., 2, Style_None)`.
pub(super) fn format_point_coordinate(value: f64) -> String {
    if value.is_finite() && value.trunc() == value && value.abs() <= i32::MAX as f64 {
        format!("{}", value as i32)
    } else {
        format!("{value:.2}")
    }
}

/// `double_to_string` (`Field.cpp:100-127`): four decimals through
/// `wxNumberFormatter::ToString(..., 4, Style_None)`, trailing zeroes removed.
pub(super) fn format_double(value: f64) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "nan".to_owned()
        } else if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    let mut text = format!("{value:.4}");
    if !text.contains(['e', 'E']) {
        if let Some(dot) = text.find('.') {
            while text.ends_with('0') {
                text.pop();
            }
            if text.len() == dot + 1 {
                text.pop();
            }
        }
        if text == "-0" {
            text = "0".to_owned();
        }
    }
    text
}

/// `string_to_double_any_separator` (`Field.cpp:129-137`) and
/// `wxString::ToDouble`: both `.` and `,` are accepted as the decimal mark.
pub(super) fn parse_decimal(text: &str) -> Option<f64> {
    let normalized = text.replace(',', ".");
    if normalized.is_empty() {
        return None;
    }
    normalized.parse::<f64>().ok()
}

fn decimal_prefix(text: &str) -> Option<f64> {
    let start = text.find(|character: char| !character.is_whitespace())?;
    let rest = &text[start..];
    (1..=rest.len())
        .rev()
        .filter(|&end| rest.is_char_boundary(end))
        .find_map(|end| rest[..end].parse::<f64>().ok())
}

fn is_approx(value: f64, boundary: f64, precision: f64) -> bool {
    (value - boundary).abs() < precision
}

/// `ConfigOptionDef::is_value_valid` (`Config.cpp:344-363`) with the
/// PointCtrl `max_precision = 4` approximation around the bounds.
pub(super) fn value_valid(value: f64, min: f64, max: f64) -> bool {
    if value.is_nan() {
        return false;
    }
    if min == 0.0 && value < 0.0 {
        return false;
    }
    let epsilon = 0.1_f64.powi(4);
    if is_approx(value, min, epsilon) || is_approx(value, max, epsilon) {
        return true;
    }
    min <= value && value <= max
}

/// `PointCtrl::get_value` (`Field.cpp:2901-2922`): both numbers must parse;
/// a failure restores the previous pair and reports `Invalid numeric.`;
/// an out-of-range pair is clamped and reports `Value is out of range.`.
pub(super) fn parse_point_field(
    x_text: &str,
    y_text: &str,
    previous: [f64; 2],
    min: f64,
    max: f64,
) -> (Option<BedShapeFieldError>, [String; 2], [f64; 2]) {
    if x_text.is_empty() || y_text.is_empty() {
        return (None, [x_text.to_owned(), y_text.to_owned()], previous);
    }
    let Some(mut x) = parse_decimal(x_text) else {
        return invalid_point(previous);
    };
    let Some(mut y) = parse_decimal(y_text) else {
        return invalid_point(previous);
    };
    if !value_valid(x, min, max) || !value_valid(y, min, max) {
        x = x.clamp(min, max);
        y = y.clamp(min, max);
        return (
            Some(BedShapeFieldError::OutOfRange),
            [format_point_coordinate(x), format_point_coordinate(y)],
            [x, y],
        );
    }
    (None, [x_text.to_owned(), y_text.to_owned()], [x, y])
}

fn invalid_point(previous: [f64; 2]) -> (Option<BedShapeFieldError>, [String; 2], [f64; 2]) {
    (
        Some(BedShapeFieldError::InvalidNumeric),
        [
            format_point_coordinate(previous[0]),
            format_point_coordinate(previous[1]),
        ],
        previous,
    )
}

/// `TextCtrl::get_value_by_opt_type` coFloat branch (`Field.cpp:475-563`).
pub(super) fn parse_diameter_field(
    text: &str,
    previous: f64,
) -> (Option<BedShapeFieldError>, String, f64) {
    if text.is_empty() {
        return (None, String::new(), previous);
    }
    if text.ends_with('%') {
        let value = -FLOAT_LIMIT;
        return (
            Some(BedShapeFieldError::NotPercentage),
            format_double(value),
            value,
        );
    }
    let normalized = text.replace(',', ".");
    if normalized == "." {
        return (None, normalized, 0.0);
    }
    let Some(mut value) = parse_decimal(&normalized) else {
        // `wxString::ToDouble` returns false but still stores the leading number;
        // without one the original reads an uninitialised stack value (kept at 0 here).
        let value = decimal_prefix(&normalized).unwrap_or(0.0);
        return (
            Some(BedShapeFieldError::InvalidNumeric),
            format_double(value),
            value,
        );
    };
    if !value_valid(value, -FLOAT_LIMIT, FLOAT_LIMIT) {
        value = value.clamp(-FLOAT_LIMIT, FLOAT_LIMIT);
        return (
            Some(BedShapeFieldError::OutOfRange),
            format_double(value),
            value,
        );
    }
    (None, normalized, value)
}
