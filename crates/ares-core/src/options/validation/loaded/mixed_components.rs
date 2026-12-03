use std::collections::{BTreeMap, BTreeSet};

use crate::{
    options::mixed_gradient,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// FilamentMixer.cpp:810–900: require a mixed slot before per-slot validation.
pub(super) fn validation_errors(raw: &ProjectSettingsRaw) -> BTreeMap<String, String> {
    let Some((mixed, components)) = component_slots(raw) else {
        return BTreeMap::new();
    };
    let slots = mixed.len();
    let ratios = complete_slots(raw, "filament_mixed_sublayer_ratios", slots);
    let gradient = complete_slots(raw, "filament_mixed_gradient", slots).and_then(slot_flags);
    if !mixed.contains(&true) {
        if let (Some(ratios), Some(gradient)) = (ratios, gradient.as_deref())
            && has_mixed_parameters(components, ratios, gradient)
        {
            return BTreeMap::from([(
                "filament_is_mixed".to_owned(),
                "must be set when mixed filament parameters are specified".to_owned(),
            )]);
        }
        return BTreeMap::new();
    }
    let ranges = complete_slots(raw, "filament_mixed_gradient_range", slots);
    let curves = complete_slots(raw, "filament_mixed_gradient_curve", slots);
    let physical = mixed.iter().filter(|&&flag| !flag).count();
    let mut component_errors = Vec::new();
    let mut ratio_errors = Vec::new();
    let mut gradient_errors = Vec::new();
    let mut range_errors = Vec::new();
    let mut curve_errors = Vec::new();
    for (index, (flag, components)) in mixed.iter().zip(components).enumerate() {
        if !flag {
            continue;
        }
        let RawConfigValue::Text(components) = components else {
            continue;
        };
        let slot = index + 1;
        let ids = match parse_component_ids(components) {
            Some(Ok(ids)) => ids,
            Some(Err(error)) => {
                component_errors.push(format!("slot {slot}: {error}"));
                continue;
            }
            None => continue,
        };
        for &component in &ids {
            let error = if component > physical {
                format!(
                    "slot {slot}: component {component} out of range (max physical filament index is {physical})"
                )
            } else if component == slot {
                format!("slot {slot}: cannot reference itself as a component")
            } else if mixed[component - 1] {
                format!("slot {slot}: component {component} references a mixed filament slot")
            } else {
                continue;
            };
            component_errors.push(error);
            break;
        }
        if let Some(ratio_list) = slot_text(ratios, index)
            && let Some(error) = ratio_error(ratio_list, ids.len())
        {
            ratio_errors.push(format!("slot {slot}: {error}"));
        }
        if !gradient.as_ref().is_some_and(|flags| flags[index]) {
            continue;
        }
        if ids.len() != 2 {
            gradient_errors.push(format!(
                "slot {slot}: gradient requires exactly 2 components"
            ));
        }
        if let Some(range) = slot_text(ranges, index)
            && let Some(error) = mixed_gradient::range_error(range)
        {
            range_errors.push(format!("slot {slot}: {error}"));
        }
        if slot_text(curves, index).is_some_and(mixed_gradient::invalid_curve) {
            curve_errors.push(format!(
                "slot {slot}: invalid curve (need at least 2 valid control points)"
            ));
        }
    }
    [
        ("filament_mixed_components", component_errors),
        ("filament_mixed_gradient", gradient_errors),
        ("filament_mixed_gradient_curve", curve_errors),
        ("filament_mixed_gradient_range", range_errors),
        ("filament_mixed_sublayer_ratios", ratio_errors),
    ]
    .into_iter()
    .filter(|(_, messages)| !messages.is_empty())
    .map(|(key, messages)| (key.to_owned(), messages.join("; ")))
    .collect()
}

// FilamentMixer.cpp:759–771: only components, ratios, and gradient flags trigger the check.
fn has_mixed_parameters(
    components: &[RawConfigValue],
    ratios: &[RawConfigValue],
    gradient: &[bool],
) -> bool {
    let mut specified = gradient.contains(&true);
    for value in components.iter().chain(ratios) {
        let RawConfigValue::Text(value) = value else {
            return false;
        };
        specified |= !value.is_empty();
    }
    specified
}

fn complete_slots<'a>(
    raw: &'a ProjectSettingsRaw,
    key: &str,
    slots: usize,
) -> Option<&'a [RawConfigValue]> {
    match raw.get(key) {
        Some(RawConfigValue::List(values)) if values.len() == slots => Some(values),
        _ => None,
    }
}

fn slot_text(values: Option<&[RawConfigValue]>, index: usize) -> Option<&str> {
    match values?.get(index)? {
        RawConfigValue::Text(text) => Some(text),
        _ => None,
    }
}

fn component_slots(raw: &ProjectSettingsRaw) -> Option<(Vec<bool>, &[RawConfigValue])> {
    let RawConfigValue::List(flags) = raw.get("filament_is_mixed")? else {
        return None;
    };
    let RawConfigValue::List(components) = raw.get("filament_mixed_components")? else {
        return None;
    };
    // OrcaSlicer.cpp:4230–4244 settles missing slots and metadata sizing first.
    if flags.len() != raw.get("filament_settings_id")?.len() || flags.len() != components.len() {
        return None;
    }
    Some((slot_flags(flags)?, components))
}

fn slot_flags(flags: &[RawConfigValue]) -> Option<Vec<bool>> {
    flags
        .iter()
        .map(|flag| match flag.token()?.as_str() {
            "0" | "false" => Some(false),
            "1" | "true" => Some(true),
            _ => None,
        })
        .collect()
}

// FilamentMixer.cpp:694–727: empty is valid, then positivity precedes count.
fn ratio_error(raw: &str, components: usize) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let ratios: Vec<_> = raw
        .split(',')
        .map(|token| Some((token, plain_decimal(token)?)))
        .collect::<Option<_>>()?;
    if let Some((token, _)) = ratios.iter().find(|(_, ratio)| *ratio <= 0.0) {
        return Some(format!("ratio must be positive (got {token})"));
    }
    (ratios.len() != components).then(|| {
        format!(
            "the ratio count must match the component count: expected {components}, got {}",
            ratios.len()
        )
    })
}

fn plain_decimal(token: &str) -> Option<f64> {
    let token = token.trim_ascii();
    if !token
        .bytes()
        .all(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.'))
    {
        return None;
    }
    let value: f64 = token.parse().ok()?;
    // Leave overflow and underflow (including rounded zero) to token parsing.
    let literal_zero = value == 0.0 && !token.bytes().any(|b| matches!(b, b'1'..=b'9'));
    (value.is_normal() || literal_zero).then_some(value)
}

// FilamentMixer.cpp:652–691 checks count and duplicates after parsing all indices.
// None defers non-ASCII, embedded NUL, and indices that narrow to zero.
fn parse_component_ids(components: &str) -> Option<Result<Vec<usize>, String>> {
    if !components.is_ascii() || components.contains('\0') {
        return None;
    }
    if components.is_empty() {
        return Some(Err("empty component list".to_owned()));
    }
    let mut ids = Vec::new();
    for token in components.split_terminator(',') {
        if token.is_empty() {
            return Some(Err("empty component index".to_owned()));
        }
        let Some(value) = decimal_index_prefix(token) else {
            return Some(Err(format!("invalid component index \"{token}\"")));
        };
        if value < 1 {
            return Some(Err(format!("component index must be >= 1 (got {token})")));
        }
        let id = value as u32;
        if id == 0 {
            return None;
        }
        ids.push(id as usize);
    }
    if ids.len() == 1 {
        return Some(Err("at least 2 components required (got 1)".to_owned()));
    }
    let mut seen = BTreeSet::new();
    if let Some(id) = ids.iter().copied().find(|&id| !seen.insert(id)) {
        return Some(Err(format!("duplicate component index {id}")));
    }
    Some(Ok(ids))
}

// Match pinned Linux std::stol, including signed 64-bit bounds on all hosts.
fn decimal_index_prefix(token: &str) -> Option<i64> {
    let prefix = token.trim_start_matches(|ch| matches!(ch, ' ' | '\t'..='\r'));
    let sign = usize::from(prefix.starts_with(['+', '-']));
    let digits = prefix
        .bytes()
        .skip(sign)
        .take_while(u8::is_ascii_digit)
        .count();
    prefix[..sign + digits].parse().ok()
}
