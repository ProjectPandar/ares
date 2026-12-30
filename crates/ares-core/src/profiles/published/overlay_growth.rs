//! Shared project-array growth and cell helpers for the published material overlay.

use crate::PublishedMaterialEntry;
use crate::profiles::project_selection::PresetRecord;
use crate::project::raw_settings::RawConfigValue;

use super::{ConfigMap, booleans, integers, raw_tokens, set_integers, set_strings, strings};

pub(super) fn array_len(map: &ConfigMap, key: &str) -> usize {
    raw_tokens(map.get(key)).len()
}

pub(super) fn is_mixed_slot(project: &ConfigMap, slot: usize) -> bool {
    booleans(project, "filament_is_mixed")
        .get(slot)
        .copied()
        .unwrap_or(false)
}

pub(super) fn move_cell(map: &mut ConfigMap, key: &str, from: usize, to: usize) {
    let Some(value) = map.get_mut(key) else {
        return;
    };
    if let RawConfigValue::List(items) = value {
        if from >= items.len() {
            return;
        }
        if to >= items.len() {
            items.resize(to + 1, RawConfigValue::Null);
        }
        items[to] = items[from].clone();
        if let Some(empty) = default_cell(key) {
            items[from] = empty;
        }
    }
}

fn default_cell(key: &str) -> Option<RawConfigValue> {
    Some(match key {
        "filament_colour"
        | "filament_multi_colour"
        | "filament_colour_type"
        | "filament_mixed_components"
        | "filament_mixed_sublayer_ratios"
        | "filament_mixed_gradient_range"
        | "filament_mixed_gradient_curve" => RawConfigValue::Text(String::new()),
        "filament_is_mixed" | "filament_mixed_gradient" | "filament_mixed_gradient_per_part" => {
            RawConfigValue::Text("0".to_owned())
        }
        "filament_map" => RawConfigValue::Text("1".to_owned()),
        "filament_nozzle_map" | "filament_volume_map" => RawConfigValue::Text("0".to_owned()),
        _ => return None,
    })
}

fn grow_array(map: &mut ConfigMap, key: &str, count: usize, fill: RawConfigValue) {
    let Some(value) = map.get_mut(key) else {
        return;
    };
    if let RawConfigValue::List(items) = value {
        if items.len() < count {
            items.resize(count, fill);
        }
    }
}

pub(super) fn grow_project(
    project: &mut ConfigMap,
    count: usize,
    slots: &[String],
    entries: &[PublishedMaterialEntry],
    records: &[PresetRecord],
) {
    let old = array_len(project, "filament_colour");
    for (key, fill) in [
        (
            "filament_colour",
            RawConfigValue::Text("#F2754E".to_owned()),
        ),
        ("filament_multi_colour", RawConfigValue::Text(String::new())),
        ("filament_colour_type", RawConfigValue::Text("1".to_owned())),
        ("filament_map", RawConfigValue::Text("1".to_owned())),
        ("filament_nozzle_map", RawConfigValue::Text("0".to_owned())),
        ("filament_volume_map", RawConfigValue::Text("0".to_owned())),
        ("filament_is_mixed", RawConfigValue::Text("0".to_owned())),
        (
            "filament_mixed_components",
            RawConfigValue::Text(String::new()),
        ),
        (
            "filament_mixed_sublayer_ratios",
            RawConfigValue::Text(String::new()),
        ),
        (
            "filament_mixed_gradient",
            RawConfigValue::Text("0".to_owned()),
        ),
        (
            "filament_mixed_gradient_range",
            RawConfigValue::Text(String::new()),
        ),
        (
            "filament_mixed_gradient_curve",
            RawConfigValue::Text(String::new()),
        ),
        (
            "filament_mixed_gradient_per_part",
            RawConfigValue::Text("0".to_owned()),
        ),
    ] {
        grow_array(project, key, count, fill);
    }
    let colours = strings(project, "filament_colour");
    if colours.len() < count {
        set_strings(project, "filament_colour", {
            let mut values = colours;
            values.resize(count, String::new());
            values
        });
    }
    let multi = strings(project, "filament_multi_colour");
    if multi.len() < count {
        let mut values = multi;
        values.resize(count, String::new());
        set_strings(project, "filament_multi_colour", values);
    }
    let types = strings(project, "filament_colour_type");
    if types.len() < count {
        let mut values = types;
        values.resize(count, "1".to_owned());
        set_strings(project, "filament_colour_type", values);
    }
    let mut maps = integers(project, "filament_map");
    if maps.len() < count {
        maps.resize(count, 1);
        set_integers(project, "filament_map", maps);
    }
    let mut nozzle = integers(project, "filament_nozzle_map");
    if nozzle.len() < count {
        nozzle.resize(count, 0);
        set_integers(project, "filament_nozzle_map", nozzle);
    }
    let mut volume = integers(project, "filament_volume_map");
    if volume.len() < count {
        volume.resize(count, 0);
        set_integers(project, "filament_volume_map", volume);
    }
    for slot in old..count {
        let mut seed = String::new();
        for entry in entries {
            if entry.slot as usize == slot && entry.publish_color && !entry.color.is_empty() {
                seed = entry.color.clone();
                break;
            }
        }
        if seed.is_empty() {
            if let Some(name) = slots.get(slot)
                && let Some(record) = records.iter().find(|record| record.name == *name)
            {
                seed = strings(record.config.0.as_map(), "filament_colour")
                    .into_iter()
                    .next()
                    .unwrap_or_default();
            }
        }
        if seed.is_empty() {
            seed = "#F2754E".to_owned();
        }
        let mut colours = strings(project, "filament_colour");
        if slot < colours.len() {
            colours[slot] = seed.clone();
            set_strings(project, "filament_colour", colours);
        }
        let mut multi = strings(project, "filament_multi_colour");
        if slot < multi.len() {
            multi[slot] = seed;
            set_strings(project, "filament_multi_colour", multi);
        }
    }
}

pub(super) fn ensure_default_vector(target: &mut ConfigMap, key: &str) {
    if target.contains_key(key) {
        return;
    }
    let Ok(Some(value)) = crate::profiles::project_refresh::keys::definition_default(key) else {
        return;
    };
    if matches!(value, RawConfigValue::List(_)) {
        target.insert(key.to_owned(), value);
    }
}

pub(super) fn material_label(entry: &PublishedMaterialEntry) -> String {
    if !entry.filament_id.is_empty() {
        entry.filament_id.clone()
    } else if !entry.publish_type_value.is_empty() {
        entry.publish_type_value.clone()
    } else {
        entry.filament_type.clone()
    }
}
