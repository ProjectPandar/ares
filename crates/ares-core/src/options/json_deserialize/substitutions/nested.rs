use super::{decode, encode_array};
use crate::options::registry::{OptionDefinition, OptionValueKind};
use crate::project::raw_settings::RawConfigValue;

pub(super) enum NestedOutcome {
    Decoded(RawConfigValue),
    StringsPartial(RawConfigValue),
}

pub(super) fn nested_array_outcome(
    definition: &OptionDefinition,
    items: &[RawConfigValue],
) -> Result<NestedOutcome, String> {
    let mut wire = encode_array(definition.kind, items)?;
    if let Ok(decoded) = decode(definition.kind, &wire) {
        return Ok(NestedOutcome::Decoded(decoded));
    }
    if definition.kind == OptionValueKind::Strings {
        let mut legacy_key = definition.key.to_owned();
        let mut legacy_wire = wire.clone();
        crate::options::legacy::handle_legacy_scalar(&mut legacy_key, &mut legacy_wire);
        if legacy_key == definition.key {
            wire = legacy_wire;
        }
        return Ok(NestedOutcome::StringsPartial(RawConfigValue::List(
            crate::options::json_deserialize::partial_strings::partial_unescape_strings(&wire)
                .into_iter()
                .map(RawConfigValue::Text)
                .collect(),
        )));
    }
    // Let the ordinary scalar/vector checks and substitution pass handle the
    // joined wire, exactly as a flat array's string does.
    Ok(NestedOutcome::Decoded(RawConfigValue::Text(wire)))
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

pub(super) fn normalize_valid_vector(
    kind: OptionValueKind,
    value: &mut RawConfigValue,
    wire: &str,
) {
    if matches!(value, RawConfigValue::List(_))
        && let Ok(decoded) = decode(kind, wire)
    {
        *value = decoded;
    }
}
