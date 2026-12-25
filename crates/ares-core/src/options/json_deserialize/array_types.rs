use crate::project::raw_settings::RawConfigValue;

/// Check JSON types before the array wire encoder, which also rejects some
/// homogeneous arrays. Like `parse_str_arr`, check each level independently.
pub(super) fn has_mixed_element_types(values: &[RawConfigValue]) -> bool {
    let Some(first) = values.first().map(std::mem::discriminant) else {
        return false;
    };
    values.iter().any(|value| {
        std::mem::discriminant(value) != first
            || matches!(value, RawConfigValue::List(items) if has_mixed_element_types(items))
    })
}

/// `Config.cpp:886-895`: `parse_str_arr` requires one element JSON type per
/// array level and only strings/arrays; nested arrays join with '#'.
pub(super) fn valid_str_array(values: &[RawConfigValue]) -> bool {
    let Some(first) = values.first() else {
        return true;
    };
    let nested = matches!(first, RawConfigValue::List(_));
    if !matches!(first, RawConfigValue::Text(_) | RawConfigValue::List(_)) {
        return false;
    }
    values.iter().all(|value| match value {
        RawConfigValue::Text(_) => !nested,
        RawConfigValue::List(items) => nested && valid_str_array(items),
        _ => false,
    })
}
