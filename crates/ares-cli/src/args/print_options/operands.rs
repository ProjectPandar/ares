use super::super::booleans::native_bool;

pub(super) fn parse_scalar_float_operand(operand: &str) -> Result<String, String> {
    let token = operand.trim();
    token
        .parse::<f64>()
        .is_ok_and(f64::is_finite)
        .then(|| token.to_owned())
        .ok_or_else(|| "expected a single finite number".to_owned())
}

pub(super) fn parse_scalar_int_operand(operand: &str) -> Result<String, String> {
    let token = operand.trim();
    token
        .parse::<i32>()
        .is_ok()
        .then(|| token.to_owned())
        .ok_or_else(|| "expected a single signed 32-bit integer".to_owned())
}

pub(super) fn parse_scalar_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1253,1262-1273: an optional input suffix is always serialized as `%`.
    let token = operand.trim();
    let number = token.strip_suffix('%').unwrap_or(token).trim_end();
    number
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .map(|_| format!("{number}%"))
        .ok_or_else(|| "expected a single finite percentage".to_owned())
}

pub(super) fn parse_scalar_float_or_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1371-1392: serialize appends `%` only for percent values;
    // deserialize streams the number and flags percent from a trailing `%`.
    let token = operand.trim();
    let (number, percent) = match token.strip_suffix('%') {
        Some(number) => (number.trim_end(), true),
        None => (token, false),
    };
    number
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .map(|_| {
            if percent {
                format!("{number}%")
            } else {
                number.to_owned()
            }
        })
        .ok_or_else(|| "expected a single finite number or percentage".to_owned())
}

pub(super) fn parse_scalar_bool_operand(operand: &str) -> Result<String, String> {
    if operand.trim().is_empty() {
        return Ok("1".to_owned());
    }
    // Config.cpp:1758–1777: normalize the single operand before deserializing.
    native_bool(operand)
        .map(|value| if value { "1" } else { "0" }.to_owned())
        .map_err(str::to_owned)
}

pub(super) fn parse_scalar_string_operand(operand: &str) -> Result<String, String> {
    // Config.cpp:1907-1910: a coString operand is stored verbatim, with
    // no unescaping and no comma splitting.
    Ok(operand.to_owned())
}

pub(super) fn parse_scalar_point_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1557-1568: exactly two coordinates, comma- or x-joined.
    let token = operand.trim();
    let separator = if token.contains(',') { ',' } else { 'x' };
    let coordinates: Vec<&str> = token.split(separator).collect();
    let valid = coordinates.len() == 2
        && coordinates
            .iter()
            .all(|coordinate| coordinate.trim().parse::<f64>().is_ok_and(f64::is_finite));
    valid
        .then(|| token.to_owned())
        .ok_or_else(|| "expected a point as two finite coordinates joined by ',' or 'x'".to_owned())
}

pub(super) fn parse_float_or_percent_operand(operand: &str) -> Result<String, String> {
    ares_core::decode_float_or_percent_vector(operand).map(|values| values.join(","))
}

pub(super) fn parse_int_operand(operand: &str, nullable: bool) -> Result<String, String> {
    operand
        .split(',')
        .map(str::trim)
        // Config.hpp:1083,1143–1150: INT_MAX is reserved for nil.
        .all(|token| {
            (nullable && token == "nil")
                || token.parse::<i32>().is_ok_and(|value| value != i32::MAX)
        })
        .then(|| operand.to_owned())
        .ok_or_else(|| {
            let suffix = if nullable { " or nil" } else { "" };
            format!("expected a comma-separated list of signed 32-bit integers (excluding INT_MAX){suffix}")
        })
}

pub(super) fn parse_bool_operand(operand: &str) -> Result<String, String> {
    if operand.is_empty() {
        return Ok("1".to_owned());
    }
    // Config.cpp:1754–1782 normalizes each element before deserializing.
    operand
        .split(',')
        .map(|item| native_bool(item).map(|value| if value { "1" } else { "0" }))
        .collect::<Result<Vec<_>, _>>()
        .map(|values| values.join(","))
        .map_err(str::to_owned)
}

pub(super) fn parse_bool_nullable_operand(operand: &str) -> Result<String, String> {
    // Config.cpp:1754–1782 normalizes each element before deserializing;
    // Config.hpp:2026-2028 additionally accepts the `nil` sentinel.
    parse_nullable_vector_operand(operand, true, |item| {
        native_bool(item)
            .map(|value| if value { "1" } else { "0" }.to_owned())
            .map_err(str::to_owned)
    })
}

pub(super) fn parse_enum_nullable_operand(
    operand: &str,
    keys: &'static [&'static str],
) -> Result<String, String> {
    // Config.hpp:2267-2289: each element must be `nil` or an exact key-map entry.
    parse_nullable_vector_operand(operand, true, |item| {
        keys.contains(&item)
            .then(|| item.to_owned())
            .ok_or_else(|| "expected a comma-separated list of enum keys or nil".to_owned())
    })
}

pub(super) fn parse_enum_operand(
    operand: &str,
    keys: &'static [&'static str],
) -> Result<String, String> {
    // Config.hpp:2275-2279: `nil` into a non-nullable enum vector is an
    // invalid value, so only exact key-map entries are accepted.
    parse_nullable_vector_operand(operand, false, |item| {
        keys.contains(&item)
            .then(|| item.to_owned())
            .ok_or_else(|| "expected a comma-separated list of enum keys".to_owned())
    })
}

pub(super) fn parse_points_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1623-1625: extended exclusion-volume syntax (`|`, `;` or
    // `..`) is rejected; every other operand passes verbatim to the lenient
    // core decode, which reads missing or non-numeric coordinates as zero.
    if operand.contains('|') || operand.contains(';') || operand.contains("..") {
        Err("expected comma-separated x/y points without extended syntax".to_owned())
    } else {
        Ok(operand.to_owned())
    }
}

pub(super) fn parse_nullable_vector_operand(
    operand: &str,
    nullable: bool,
    element: impl Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    // Config.hpp:2273: the comma split emits no trailing empty item, which
    // `split_terminator` mirrors, matching `resolve()` below.
    let items: Vec<&str> = operand.split_terminator(',').map(str::trim).collect();
    if items.is_empty() {
        return Err("expected a comma-separated list with at least one element".to_owned());
    }
    items
        .iter()
        .map(|item| {
            if nullable && *item == "nil" {
                Ok("nil".to_owned())
            } else {
                element(item)
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|values| values.join(","))
}
