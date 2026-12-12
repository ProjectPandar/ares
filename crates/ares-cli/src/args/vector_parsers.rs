use super::booleans::native_bool;

pub(super) fn parse_float_operand(operand: &str) -> Result<String, String> {
    parse_nullable_vector_operand(operand, false, |token| {
        token
            .parse::<f64>()
            .is_ok_and(f64::is_finite)
            .then(|| token.to_owned())
            .ok_or_else(|| "expected a comma-separated list of finite numbers".to_owned())
    })
}

pub(super) fn parse_float_or_percent_operand(operand: &str) -> Result<String, String> {
    ares_core::decode_float_or_percent_vector(operand).map(|values| values.join(","))
}

pub(super) fn parse_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1298–1329: an optional input suffix is always serialized as `%`.
    parse_nullable_vector_operand(operand, false, |token| {
        let number = token.strip_suffix('%').unwrap_or(token).trim_end();
        number
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(|_| format!("{number}%"))
            .ok_or_else(|| "expected a comma-separated list of finite percentages".to_owned())
    })
}

pub(super) fn parse_int_operand(operand: &str, nullable: bool) -> Result<String, String> {
    // Config.hpp:1083,1143–1150: INT_MAX is reserved for nil.
    let suffix = if nullable { " or nil" } else { "" };
    parse_nullable_vector_operand(operand, nullable, |token| {
        token
            .parse::<i32>()
            .is_ok_and(|value| value != i32::MAX)
            .then(|| token.to_owned())
            .ok_or_else(|| {
                format!(
                    "expected a comma-separated list of signed 32-bit integers (excluding INT_MAX){suffix}"
                )
            })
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
