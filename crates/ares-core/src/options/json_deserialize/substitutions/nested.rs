use super::{decode, encode_array};
use crate::options::registry::{OptionDefinition, OptionValueKind};
use crate::project::raw_settings::RawConfigValue;

pub(super) enum NestedOutcome {
    Decoded(RawConfigValue),
    Aborted(Option<RawConfigValue>),
}

pub(super) fn nested_array_outcome(
    definition: &OptionDefinition,
    items: &[RawConfigValue],
) -> Result<NestedOutcome, String> {
    let wire = encode_array(definition.kind, items)?;
    if let Ok(decoded) = decode(definition.kind, &wire) {
        return Ok(NestedOutcome::Decoded(decoded));
    }
    let partial = if definition.kind == OptionValueKind::Strings {
        Some(RawConfigValue::List(
            crate::options::json_deserialize::partial_strings::partial_unescape_strings(&wire)
                .into_iter()
                .map(RawConfigValue::Text)
                .collect(),
        ))
    } else {
        None
    };
    Ok(NestedOutcome::Aborted(partial))
}

pub(super) fn apply_nested_outcome_value(
    value: &mut RawConfigValue,
    outcome: NestedOutcome,
) -> (bool, bool) {
    match outcome {
        NestedOutcome::Decoded(decoded) => {
            *value = decoded;
            (false, false)
        }
        NestedOutcome::Aborted(partial) => {
            if let Some(partial) = partial {
                *value = partial;
                return (true, false);
            }
            (true, true)
        }
    }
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
