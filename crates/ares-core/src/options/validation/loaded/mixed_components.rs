use std::collections::{BTreeMap, BTreeSet};

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

/// FilamentMixer.cpp:838–887: parse components, then check references, ratios and gradient arity.
pub(super) fn validation_errors(raw: &ProjectSettingsRaw) -> BTreeMap<String, String> {
    let Some((mixed, components)) = component_slots(raw) else {
        return BTreeMap::new();
    };
    let ratios = match raw.get("filament_mixed_sublayer_ratios") {
        Some(RawConfigValue::List(ratios)) if ratios.len() == mixed.len() => Some(ratios),
        _ => None,
    };
    let gradient = match raw.get("filament_mixed_gradient") {
        Some(RawConfigValue::List(flags)) if flags.len() == mixed.len() => slot_flags(flags),
        _ => None,
    };
    let physical = mixed.iter().filter(|&&flag| !flag).count();
    let mut reference_errors = Vec::new();
    let mut ratio_errors = Vec::new();
    let mut gradient_errors = Vec::new();
    for (index, (flag, components)) in mixed.iter().zip(components).enumerate() {
        if !flag {
            continue;
        }
        let RawConfigValue::Text(components) = components else {
            continue;
        };
        let Some(ids) = component_ids(components) else {
            continue;
        };
        let slot = index + 1;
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
            reference_errors.push(error);
            break;
        }
        if let Some(RawConfigValue::Text(ratio_list)) = ratios.and_then(|values| values.get(index))
            && let Some(error) = ratio_error(ratio_list, ids.len())
        {
            ratio_errors.push(format!("slot {slot}: {error}"));
        }
        if ids.len() != 2 && gradient.as_ref().is_some_and(|flags| flags[index]) {
            gradient_errors.push(format!(
                "slot {slot}: gradient requires exactly 2 components"
            ));
        }
    }
    [
        ("filament_mixed_components", reference_errors),
        ("filament_mixed_gradient", gradient_errors),
        ("filament_mixed_sublayer_ratios", ratio_errors),
    ]
    .into_iter()
    .filter(|(_, messages)| !messages.is_empty())
    .map(|(key, messages)| (key.to_owned(), messages.join("; ")))
    .collect()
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

// FilamentMixer.cpp:652–694 parses the whole list before checking references.
fn component_ids(components: &str) -> Option<Vec<usize>> {
    let mut seen = BTreeSet::new();
    let ids: Vec<_> = components
        .split(',')
        .map(|token| {
            if !token.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let id = token.parse::<u32>().ok()? as usize;
            (id != 0 && seen.insert(id)).then_some(id)
        })
        .collect::<Option<_>>()?;
    (ids.len() >= 2).then_some(ids)
}
