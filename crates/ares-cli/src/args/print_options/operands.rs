use super::super::booleans::native_bool;

pub(super) fn parse_scalar_float_operand(operand: &str) -> Result<String, String> {
    ares_core::scalar_float_prefix(operand)
        .ok_or_else(|| "expected a single finite number".to_owned())
}

pub(super) fn parse_scalar_int_operand(operand: &str) -> Result<String, String> {
    // ConfigOptionInt (`Config.hpp:1040-1050`): in-range decimal prefix wins.
    ares_core::scalar_int_prefix(operand)
        .ok_or_else(|| "expected a single signed 32-bit integer".to_owned())
}

pub(super) fn parse_scalar_percent_operand(operand: &str) -> Result<String, String> {
    // ConfigOptionPercent (Config.hpp:1237-1273) inherits the scalar float
    // prefix extraction; serialize always appends `%`.
    ares_core::scalar_float_prefix(operand)
        .map(|number| format!("{number}%"))
        .ok_or_else(|| "expected a single finite percentage".to_owned())
}

pub(super) fn parse_scalar_float_or_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1371-1392: deserialize streams the numeric prefix and marks
    // the value as percent when `%` appears anywhere in the operand.
    let number = ares_core::scalar_float_prefix(operand)
        .ok_or_else(|| "expected a single finite number or percentage".to_owned())?;
    if operand.contains('%') {
        Ok(format!("{number}%"))
    } else {
        Ok(number)
    }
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
    if operand.is_empty() {
        return Ok(String::new());
    }
    ares_core::decode_float_or_percent_vector(operand).map(|values| values.join(","))
}

pub(super) fn parse_int_operand(operand: &str, nullable: bool) -> Result<String, String> {
    // Config.hpp:1116-1137: an empty integer-vector operand contributes no elements.
    if operand.is_empty() {
        return Ok(String::new());
    }
    // Config.hpp:1083,1143–1150: INT_MAX is reserved for nil.
    let suffix = if nullable { " or nil" } else { "" };
    parse_nullable_vector_operand(operand, nullable, |token| {
        if token.is_empty() {
            return Err("empty Orca integer vector element".to_owned());
        }
        if token == "nil" {
            return Err("nil in a non-nullable Orca integer vector".to_owned());
        }
        let bytes = token.as_bytes();
        let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
        let has_digits = bytes
            .get(start..)
            .is_some_and(|rest| rest.first().is_some_and(|byte| byte.is_ascii_digit()));
        if !has_digits {
            // Config.hpp:1127-1131: failed int extraction writes and pushes zero.
            return Ok("0".to_owned());
        }
        let invalid = || {
            format!(
                "expected a comma-separated list of signed 32-bit integers (excluding INT_MAX){suffix}"
            )
        };
        let prefix = ares_core::scalar_int_prefix(token).ok_or_else(invalid)?;
        if prefix.parse::<i32>().ok() == Some(i32::MAX) {
            return Err(invalid());
        }
        Ok(prefix)
    })
}

pub(super) fn parse_bool_operand(operand: &str) -> Result<String, String> {
    if operand.is_empty() {
        return Ok("1".to_owned());
    }
    // Config.cpp:1754–1782 normalizes each element before deserializing.
    parse_nullable_vector_operand(operand, false, |item| {
        native_bool(item)
            .map(|value| if value { "1" } else { "0" }.to_owned())
            .map_err(str::to_owned)
    })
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
    // Config.hpp:2262-2289: an empty enum-vector operand contributes no elements.
    if operand.is_empty() {
        return Ok(String::new());
    }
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
    // Config.hpp:2262-2289: an empty enum-vector operand contributes no elements.
    if operand.is_empty() {
        return Ok(String::new());
    }
    // Config.hpp:2275-2279: `nil` into a non-nullable enum vector is an
    // invalid value, so only exact key-map entries are accepted.
    parse_nullable_vector_operand(operand, false, |item| {
        keys.contains(&item)
            .then(|| item.to_owned())
            .ok_or_else(|| "expected a comma-separated list of enum keys".to_owned())
    })
}

pub(in crate::args) fn parse_nozzle_volume_type(operand: &str) -> Result<String, String> {
    // Config.cpp:1814-1821,1849-1854: an empty attached operand (`--nozzle-volume-type=`)
    // consumes the next token and fails enum deserialization with exit 254.
    if operand.is_empty() {
        return Err("expected a comma-separated list of enum keys".to_owned());
    }
    let keys = ares_core::option_definition("nozzle_volume_type")
        .and_then(|definition| definition.enum_type_keys)
        .unwrap_or_default();
    parse_enum_operand(operand, keys)
}

pub(super) fn flatten_enum_operands<'a>(
    operands: impl IntoIterator<Item = &'a String>,
) -> Vec<String> {
    operands
        .into_iter()
        .flat_map(|operand| operand.split_terminator(',').map(str::trim))
        .map(str::to_owned)
        .collect()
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
