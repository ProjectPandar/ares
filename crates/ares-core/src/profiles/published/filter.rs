//! `PublishSettings.cpp:371-595`: published payload filtering and masking.

use std::collections::{BTreeMap, BTreeSet};

use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;
use crate::{ConfigOverrides, OptionValueKind, SliceError, option_definition};

use super::keys::{is_printer_key, publish_base_key, publish_key_index};
use super::variant::{columns_from_config_raw, resolved_column_raw};

const MATERIAL_IDENTITY_KEYS: &[&str] = &[
    "filament_colour",
    "filament_type",
    "filament_vendor",
    "filament_ids",
    "filament_diameter",
    "filament_self_index",
    "filament_extruder_variant",
];

const PLATE_GEOMETRY_KEYS: &[&str] = &["wipe_tower_x", "wipe_tower_y", "wipe_tower_rotation_angle"];

fn is_vector_kind(kind: OptionValueKind) -> bool {
    !matches!(
        kind,
        OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
            | OptionValueKind::Bool
            | OptionValueKind::Enum
            | OptionValueKind::String
            | OptionValueKind::Point
    )
}

fn default_vector(key: &str) -> Option<Vec<RawConfigValue>> {
    let definition = option_definition(key)?;
    if !is_vector_kind(definition.kind) {
        return None;
    }
    let value = crate::profiles::project_refresh::keys::definition_default(key).ok()??;
    match value {
        RawConfigValue::List(items) if !items.is_empty() => Some(items),
        _ => None,
    }
}

fn can_mask_slots(key: &str, value: &RawConfigValue) -> bool {
    let RawConfigValue::List(items) = value else {
        return false;
    };
    !items.is_empty() && default_vector(key).is_some()
}

fn mask_slots(value: &mut RawConfigValue, key: &str, keep: &BTreeSet<usize>) {
    let Some(defaults) = default_vector(key) else {
        return;
    };
    let Some(item) = defaults.first() else {
        return;
    };
    if let RawConfigValue::List(items) = value {
        for index in 0..items.len() {
            if !keep.contains(&index) {
                items[index] = item.clone();
            }
        }
    }
}

pub fn filter_published_config(
    full_config: &ConfigOverrides,
    published_keys: &[String],
    material_keys: &[PublishedMaterialEntry],
) -> Result<ConfigOverrides, SliceError> {
    let full = full_config.raw_map();
    let mut base_keys = BTreeSet::new();
    let mut mask_exempt = BTreeSet::new();
    let mut slot_mask: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut material_masked = BTreeSet::new();
    let mut column_masked = BTreeSet::new();

    for key in MATERIAL_IDENTITY_KEYS.iter().chain(PLATE_GEOMETRY_KEYS) {
        base_keys.insert((*key).to_owned());
        mask_exempt.insert((*key).to_owned());
    }
    for key in published_keys {
        let base = publish_base_key(key).to_owned();
        if base.is_empty() {
            continue;
        }
        base_keys.insert(base.clone());
        if is_printer_key(&base) || crate::print_options_with_variant().contains(&base.as_str()) {
            if let Some(index) = publish_key_index(key) {
                slot_mask.entry(base).or_default().insert(index);
            } else {
                mask_exempt.insert(base);
            }
        } else {
            mask_exempt.insert(base);
        }
    }

    let self_index: Vec<i64> = match full.get("filament_self_index") {
        Some(RawConfigValue::List(items)) => items
            .iter()
            .filter_map(|item| match item {
                RawConfigValue::Text(text) => text.parse().ok(),
                RawConfigValue::Number(number) => number.as_i64(),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let identity_layout = self_index.is_empty()
        || self_index
            .iter()
            .enumerate()
            .all(|(index, value)| *value == index as i64 + 1);

    let variant_keys = crate::filament_options_with_variant();
    let mut add_material_key = |entry: &PublishedMaterialEntry, key: &str| {
        let base = publish_base_key(key).to_owned();
        if base.is_empty() {
            return;
        }
        if entry.slot < 0 {
            base_keys.insert(base);
            return;
        }
        if !variant_keys.contains(&base.as_str()) {
            base_keys.insert(base.clone());
            slot_mask
                .entry(base.clone())
                .or_default()
                .insert(entry.slot as usize);
            material_masked.insert(base);
            return;
        }
        let columns = columns_from_config_raw(&full, entry.slot as usize);
        let supplied = publish_key_index(key);
        if let Some(column) = supplied {
            let valid = if columns.is_empty() {
                column == entry.slot as usize
            } else {
                columns.contains(&column)
            };
            if !valid {
                return;
            }
        }
        if columns.is_empty() && !identity_layout {
            return;
        }
        base_keys.insert(base.clone());
        if entry.full {
            if columns.is_empty() {
                slot_mask
                    .entry(base.clone())
                    .or_default()
                    .insert(entry.slot as usize);
                material_masked.insert(base);
            } else {
                slot_mask
                    .entry(base.clone())
                    .or_default()
                    .extend(columns.iter().copied());
                material_masked.insert(base.clone());
                column_masked.insert(base);
            }
            return;
        }
        if let Some(column) = supplied {
            if columns.is_empty() {
                slot_mask
                    .entry(base.clone())
                    .or_default()
                    .insert(entry.slot as usize);
                material_masked.insert(base);
            } else {
                slot_mask.entry(base.clone()).or_default().insert(column);
                material_masked.insert(base.clone());
                column_masked.insert(base);
            }
            return;
        }
        let resolved = resolved_column_raw(&full, entry.slot as usize);
        if let Some(column) = resolved.file_column
            && !columns.is_empty()
        {
            slot_mask.entry(base.clone()).or_default().insert(column);
            material_masked.insert(base.clone());
            column_masked.insert(base);
        } else {
            slot_mask
                .entry(base.clone())
                .or_default()
                .insert(entry.slot as usize);
            material_masked.insert(base);
        }
    };
    for entry in material_keys {
        for key in &entry.keys {
            add_material_key(entry, key);
        }
        for key in &entry.full_keys {
            add_material_key(entry, key);
        }
    }

    let mut filtered = BTreeMap::new();
    for key in base_keys {
        let Some(value) = full.get(&key) else {
            continue;
        };
        let keep = slot_mask.get(&key);
        let needs_masking = !mask_exempt.contains(&key) && keep.is_some_and(|set| !set.is_empty());
        if needs_masking && !can_mask_slots(&key, value) {
            continue;
        }
        if needs_masking && column_masked.contains(&key) {
            let layout_size = if !self_index.is_empty() {
                self_index.len()
            } else {
                match full.get("filament_extruder_variant") {
                    Some(RawConfigValue::List(items)) => items.len(),
                    _ => 0,
                }
            };
            if layout_size > 0 {
                let vector_len = match value {
                    RawConfigValue::List(items) => items.len(),
                    _ => 1,
                };
                if vector_len != layout_size {
                    continue;
                }
            }
        }
        if needs_masking && material_masked.contains(&key) {
            let vector_len = match value {
                RawConfigValue::List(items) => items.len(),
                _ => 1,
            };
            if let Some(set) = keep
                && set.iter().any(|index| *index >= vector_len)
            {
                continue;
            }
        }
        let mut cloned = value.clone();
        if needs_masking && let Some(keep) = keep {
            mask_slots(&mut cloned, &key, keep);
        }
        filtered.insert(key, cloned);
    }
    ConfigOverrides::from_raw_map(filtered)
}
