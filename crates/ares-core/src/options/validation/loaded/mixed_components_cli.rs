use std::collections::BTreeMap;

use crate::{options::mixed_gradient, project::raw_settings::RawConfigValue};

use super::mixed_components::{parse_component_ids, ratio_error, slot_flags};

/// `FilamentMixer.cpp:759-906`: CLI setup sees each option over `FullPrintConfig`
/// defaults (`PrintConfig.cpp:3545-3588`) before any project is loaded.
pub(crate) fn cli_validation_errors(
    raw: &BTreeMap<String, RawConfigValue>,
) -> BTreeMap<String, String> {
    let is_mixed = option_values(raw, "filament_is_mixed", "0");
    let components = text_values(&option_values(raw, "filament_mixed_components", ""));
    let ratios = text_values(&option_values(raw, "filament_mixed_sublayer_ratios", ""));
    let gradients = option_values(raw, "filament_mixed_gradient", "0");
    let ranges = text_values(&option_values(raw, "filament_mixed_gradient_range", ""));
    let curves = text_values(&option_values(raw, "filament_mixed_gradient_curve", ""));
    let Some(mixed) = slot_flags(&is_mixed) else {
        return BTreeMap::new();
    };
    let gradient_flags = slot_flags(&gradients).unwrap_or_default();
    let mut errors = BTreeMap::new();
    let mixed_present = mixed.iter().any(|&flag| flag);
    let gradient_specified = gradient_flags.iter().any(|&flag| flag);
    let curve_specified = curves.iter().any(|curve| !curve.is_empty());
    if !mixed_present {
        if components.iter().any(|value| !value.is_empty())
            || ratios.iter().any(|value| !value.is_empty())
            || gradient_specified
        {
            errors.insert(
                "filament_is_mixed".to_owned(),
                "must be set when mixed filament parameters are specified".to_owned(),
            );
        }
        return errors;
    }

    let slot_count = mixed.len();
    if components.len() != slot_count {
        append_error(
            &mut errors,
            "filament_mixed_components",
            format!(
                "array size {} does not match filament slot count {slot_count}",
                components.len()
            ),
        );
    }
    if ratios.len() != slot_count {
        append_error(
            &mut errors,
            "filament_mixed_sublayer_ratios",
            format!(
                "array size {} does not match filament slot count {slot_count}",
                ratios.len()
            ),
        );
    }
    if gradient_specified {
        if gradient_flags.len() != slot_count {
            append_error(
                &mut errors,
                "filament_mixed_gradient",
                format!(
                    "array size {} does not match filament slot count {slot_count}",
                    gradient_flags.len()
                ),
            );
        }
        if ranges.len() != slot_count {
            append_error(
                &mut errors,
                "filament_mixed_gradient_range",
                format!(
                    "array size {} does not match filament slot count {slot_count}",
                    ranges.len()
                ),
            );
        }
    }
    if curve_specified && curves.len() != slot_count {
        append_error(
            &mut errors,
            "filament_mixed_gradient_curve",
            format!(
                "array size {} does not match filament slot count {slot_count}",
                curves.len()
            ),
        );
    }

    let physical = mixed.iter().filter(|&&flag| !flag).count();
    for (index, &flag) in mixed.iter().enumerate() {
        if !flag {
            continue;
        }
        let slot = index + 1;
        let component_text = components.get(index).map(String::as_str).unwrap_or("");
        let ids = match parse_component_ids(component_text) {
            Some(Ok(ids)) => ids,
            Some(Err(error)) => {
                append_error(
                    &mut errors,
                    "filament_mixed_components",
                    format!("slot {slot}: {error}"),
                );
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
            append_error(&mut errors, "filament_mixed_components", error);
            break;
        }
        let ratio_text = ratios.get(index).map(String::as_str).unwrap_or("");
        if let Some(error) = ratio_error(ratio_text, ids.len()) {
            append_error(
                &mut errors,
                "filament_mixed_sublayer_ratios",
                format!("slot {slot}: {error}"),
            );
        }
        if !gradient_flags.get(index).copied().unwrap_or(false) {
            continue;
        }
        if ids.len() != 2 {
            append_error(
                &mut errors,
                "filament_mixed_gradient",
                format!("slot {slot}: gradient requires exactly 2 components"),
            );
        }
        if gradient_specified {
            let range_text = ranges.get(index).map(String::as_str).unwrap_or("");
            if let Some(error) = mixed_gradient::range_error(range_text) {
                append_error(
                    &mut errors,
                    "filament_mixed_gradient_range",
                    format!("slot {slot}: {error}"),
                );
            }
        }
        if curve_specified {
            let curve_text = curves.get(index).map(String::as_str).unwrap_or("");
            if mixed_gradient::invalid_curve(curve_text) {
                append_error(
                    &mut errors,
                    "filament_mixed_gradient_curve",
                    format!("slot {slot}: invalid curve (need at least 2 valid control points)"),
                );
            }
        }
    }
    errors
}

fn option_values(
    raw: &BTreeMap<String, RawConfigValue>,
    key: &str,
    default: &str,
) -> Vec<RawConfigValue> {
    match raw.get(key) {
        Some(RawConfigValue::Text(token)) => vec![RawConfigValue::Text(token.clone())],
        Some(RawConfigValue::List(values)) => values.clone(),
        Some(value) => vec![value.clone()],
        None => vec![RawConfigValue::Text(default.to_owned())],
    }
}

fn text_values(values: &[RawConfigValue]) -> Vec<String> {
    values
        .iter()
        .map(|value| match value {
            RawConfigValue::Text(text) => text.clone(),
            _ => value.token().unwrap_or_default(),
        })
        .collect()
}

fn append_error(errors: &mut BTreeMap<String, String>, key: &str, message: String) {
    errors
        .entry(key.to_owned())
        .and_modify(|existing| {
            existing.push_str("; ");
            existing.push_str(&message);
        })
        .or_insert(message);
}
