use std::collections::BTreeSet;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

/// FilamentMixer.cpp:838–874: report the first invalid reference per mixed slot.
pub(super) fn reference_error(raw: &ProjectSettingsRaw) -> Option<String> {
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
    let mixed: Vec<bool> = flags
        .iter()
        .map(|flag| match flag.token()?.as_str() {
            "0" | "false" => Some(false),
            "1" | "true" => Some(true),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let physical = mixed.iter().filter(|&&flag| !flag).count();
    let mut errors = Vec::new();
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
        for component in ids {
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
            errors.push(error);
            break;
        }
    }
    (!errors.is_empty()).then(|| errors.join("; "))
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
