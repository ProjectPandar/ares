use std::collections::BTreeSet;

use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;

use super::super::catalog::uniquify;
use super::super::keys::{is_structural_key, publish_base_key, publish_material_base_name};
use super::super::variant::publish_filament_columns;
use super::super::{ConfigMap, integers, set_strings, strings};
use super::state::MaterialState;
use crate::profiles::project_refresh::is_vector;

struct FullCopyContext<'a> {
    entry: &'a PublishedMaterialEntry,
    label: &'a str,
    full_columns: &'a [usize],
    author_variants: &'a [String],
    author_layout: bool,
    copied: &'a mut BTreeSet<String>,
}

fn copy_full_key(
    new_cfg: &mut ConfigMap,
    payload: &ConfigMap,
    skipped: &mut Vec<String>,
    key: &str,
    context: &mut FullCopyContext<'_>,
) {
    let base_key = publish_base_key(key);
    if is_structural_key(base_key)
        || base_key == "filament_extruder_variant"
        || base_key == "filament_self_index"
    {
        return;
    }
    let Some(src) = payload.get(base_key) else {
        return;
    };
    if !crate::option_definition(base_key).is_some_and(|definition| is_vector(definition.kind)) {
        return;
    }
    let RawConfigValue::List(src_items) = src else {
        return;
    };
    let Some(RawConfigValue::List(dst_items)) = new_cfg.get_mut(base_key) else {
        skipped.push(format!("material:{} ({base_key})", context.label));
        return;
    };
    if dst_items.is_empty() {
        skipped.push(format!("material:{} ({base_key})", context.label));
        return;
    }
    if crate::filament_options_with_variant().contains(&base_key) {
        if !context.author_layout
            || context
                .full_columns
                .iter()
                .any(|column| *column >= src_items.len())
        {
            return;
        }
        *dst_items = context
            .full_columns
            .iter()
            .map(|column| src_items[*column].clone())
            .collect::<Vec<_>>();
        context.copied.insert(base_key.to_owned());
        return;
    }
    if context.entry.slot < 0 || context.entry.slot as usize >= src_items.len() {
        return;
    }
    dst_items[0] = src_items[context.entry.slot as usize].clone();
}

fn drop_unaligned_keys(
    new_cfg: &mut ConfigMap,
    skipped: &mut Vec<String>,
    context: &FullCopyContext<'_>,
) {
    let receiver_variants = strings(new_cfg, "filament_extruder_variant");
    let same_layout = receiver_variants.len() <= 1 || receiver_variants == context.author_variants;
    let keys = new_cfg.keys().cloned().collect::<Vec<_>>();
    for key in keys {
        if key == "filament_extruder_variant"
            || !crate::filament_options_with_variant().contains(&key.as_str())
            || context.copied.contains(&key)
        {
            continue;
        }
        let Some(RawConfigValue::List(items)) = new_cfg.get(&key) else {
            continue;
        };
        if same_layout && items.len() == context.full_columns.len() {
            continue;
        }
        skipped.push(format!(
            "material:{} ({key}, the file carries no value for its variant)",
            context.label
        ));
        new_cfg.remove(&key);
    }
}

pub(super) fn apply_full_entry(
    state: &mut MaterialState<'_>,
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
        let payload = &state.payload;
        let skipped = &mut state.skipped;
        let mut context = FullCopyContext {
            entry,
            label,
            full_columns: &full_columns,
            author_variants: &author_variants,
            author_layout,
            copied: &mut copied_variant_keys,
        };
        for key in &entry.full_keys {
            copy_full_key(&mut new_cfg, payload, skipped, key, &mut context);
        }
        if author_layout {
            drop_unaligned_keys(&mut new_cfg, skipped, &context);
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
