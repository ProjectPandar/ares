use std::collections::BTreeSet;

use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;

use super::super::catalog::uniquify;
use super::super::keys::{is_structural_key, publish_base_key, publish_material_base_name};
use super::super::overlay_slot::is_vector_key;
use super::super::variant::publish_filament_columns;
use super::super::{integers, set_strings, strings};
use super::state::MaterialState;

pub(super) fn apply_full_entry(
    state: &mut MaterialState,
    entry: &PublishedMaterialEntry,
    slot: usize,
    label: &str,
) {
    let self_index = integers(&state.payload, "filament_self_index");
    let full_columns = if entry.slot >= 0 {
        publish_filament_columns(&self_index, entry.slot as usize)
    } else {
        Vec::new()
    };
    let source_variants = strings(&state.payload, "filament_extruder_variant");
    let author_variants = full_columns
        .iter()
        .filter_map(|column| source_variants.get(*column).cloned())
        .collect::<Vec<_>>();
    let author_layout = !full_columns.is_empty() && author_variants.len() == full_columns.len();
    let mut dedup_key = format!("{}\x1f{}", entry.setting_id, entry.preset_name);
    if dedup_key == "\x1f" {
        dedup_key.push_str(&slot.to_string());
    } else if !entry.filament_id.is_empty() {
        dedup_key.push('\x1f');
        dedup_key.push_str(&entry.filament_id);
    }
    for variant in &author_variants {
        dedup_key.push('\x1f');
        dedup_key.push_str(variant);
    }
    let new_name = if let Some((name, _)) = state.full_dedup.get(&dedup_key) {
        name.clone()
    } else {
        let mut new_cfg = state.stored_config(&state.slots[slot]);
        let mut copied_variant_keys = BTreeSet::new();
        for key in &entry.full_keys {
            let base_key = publish_base_key(key);
            if is_structural_key(base_key)
                || base_key == "filament_extruder_variant"
                || base_key == "filament_self_index"
            {
                continue;
            }
            let Some(src) = state.payload.get(base_key) else {
                continue;
            };
            if !is_vector_key(base_key) {
                continue;
            }
            let RawConfigValue::List(src_items) = src else {
                continue;
            };
            let Some(dst) = new_cfg.get_mut(base_key) else {
                state.skipped.push(format!("material:{label} ({base_key})"));
                continue;
            };
            let RawConfigValue::List(dst_items) = dst else {
                state.skipped.push(format!("material:{label} ({base_key})"));
                continue;
            };
            if dst_items.is_empty() {
                state.skipped.push(format!("material:{label} ({base_key})"));
                continue;
            }
            if crate::filament_options_with_variant().contains(&base_key) {
                if !author_layout || full_columns.iter().any(|column| *column >= src_items.len()) {
                    continue;
                }
                *dst_items = full_columns
                    .iter()
                    .map(|column| src_items[*column].clone())
                    .collect();
                copied_variant_keys.insert(base_key.to_owned());
            } else {
                if entry.slot < 0 || entry.slot as usize >= src_items.len() {
                    continue;
                }
                dst_items[0] = src_items[entry.slot as usize].clone();
            }
        }
        if author_layout {
            let receiver_variants = strings(&new_cfg, "filament_extruder_variant");
            let same_layout = receiver_variants == author_variants || receiver_variants.len() <= 1;
            let keys = new_cfg.keys().cloned().collect::<Vec<_>>();
            for key in keys {
                if key == "filament_extruder_variant"
                    || !crate::filament_options_with_variant().contains(&key.as_str())
                    || copied_variant_keys.contains(&key)
                {
                    continue;
                }
                let drop = match new_cfg.get(&key) {
                    Some(RawConfigValue::List(items)) => {
                        !same_layout || items.len() != full_columns.len()
                    }
                    _ => false,
                };
                if drop {
                    state.skipped.push(format!(
                        "material:{label} ({key}, the file carries no value for its variant)"
                    ));
                    new_cfg.remove(&key);
                }
            }
            set_strings(
                &mut new_cfg,
                "filament_extruder_variant",
                author_variants.clone(),
            );
        }
        if entry.publish_color && !entry.color.is_empty() {
            let mut colours = strings(&new_cfg, "filament_colour");
            if colours.is_empty() {
                colours.push(entry.color.clone());
            } else {
                colours[0] = entry.color.clone();
            }
            set_strings(&mut new_cfg, "filament_colour", colours);
        }
        super::super::keys::make_publish_universal_raw(&mut new_cfg);
        let base_name = if entry.preset_name.is_empty() {
            String::new()
        } else {
            publish_material_base_name(&entry.preset_name)
        };
        let base_name = if base_name.is_empty() {
            let fallback = if !entry.filament_id.is_empty() {
                entry.filament_id.clone()
            } else if !entry.publish_type_value.is_empty() {
                entry.publish_type_value.clone()
            } else {
                entry.filament_type.clone()
            };
            if fallback.is_empty() {
                "Published Filament".to_owned()
            } else {
                fallback
            }
        } else {
            base_name
        };
        let exists = |name: &str| {
            state.slots.iter().any(|slot| slot == name)
                || state.configs.contains_key(name)
                || state.records.iter().any(|record| record.name == name)
        };
        let new_name = uniquify(&base_name, &exists);
        set_strings(&mut new_cfg, "filament_settings_id", vec![new_name.clone()]);
        state.add_detached(new_name.clone(), new_cfg.clone(), entry.filament_id.clone());
        state
            .full_dedup
            .insert(dedup_key, (new_name.clone(), new_cfg));
        new_name
    };
    let old_name = state.slots[slot].clone();
    state.slots[slot] = new_name.clone();
    state.material_applied = true;
    state
        .replacements
        .push(format!("slot {slot}: {old_name} -> {new_name}"));
    if entry.publish_color && !entry.color.is_empty() {
        state.set_project_colour(slot, &entry.color);
    } else if new_name != old_name {
        let seed = strings(&state.stored_config(&new_name), "filament_colour")
            .into_iter()
            .next()
            .or_else(|| Some(super::super::overlay_place::default_colour()))
            .unwrap_or_default();
        if !seed.is_empty() {
            state.set_project_colour(slot, &seed);
        }
    }
    let mut colour_types = strings(&state.project, "filament_colour_type");
    if slot < colour_types.len() {
        colour_types[slot] = "1".to_owned();
        set_strings(&mut state.project, "filament_colour_type", colour_types);
    }
}
