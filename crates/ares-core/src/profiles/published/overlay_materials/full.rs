use crate::PublishedMaterialEntry;
use crate::profiles::PresetConfig;
use crate::profiles::project_selection::PresetRecord;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::super::keys::{is_structural_key, publish_base_key, publish_material_base_name};
use super::super::overlay_growth::ensure_default_vector;
use super::super::overlay_slot::{is_vector_key, uniquify};
use super::super::{ConfigMap, set_strings, strings};
use super::state::MaterialState;

pub(super) fn copy_full_key(new_cfg: &mut ConfigMap, slot: usize, key: &str, payload: &ConfigMap) {
    let base = publish_base_key(key);
    if is_structural_key(base)
        || base == "filament_extruder_variant"
        || base == "filament_self_index"
    {
        return;
    }
    let Some(src) = payload.get(base) else {
        return;
    };
    if !is_vector_key(base) {
        return;
    }
    let RawConfigValue::List(src_items) = src else {
        return;
    };
    ensure_default_vector(new_cfg, base);
    let Some(RawConfigValue::List(dst_items)) = new_cfg.get_mut(base) else {
        return;
    };
    if dst_items.is_empty() {
        return;
    }
    if crate::filament_options_with_variant().contains(&base) {
        let columns = super::super::variant::columns_from_config_raw(payload, slot);
        if !columns.is_empty() && columns.iter().all(|column| *column < src_items.len()) {
            *dst_items = columns
                .iter()
                .map(|column| src_items[*column].clone())
                .collect();
        }
    } else if slot < src_items.len() {
        dst_items[0] = src_items[slot].clone();
    }
}

fn detached_base_name(entry: &PublishedMaterialEntry) -> String {
    if !entry.preset_name.is_empty() {
        let base = publish_material_base_name(&entry.preset_name);
        if !base.is_empty() {
            return base;
        }
    }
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
}

fn sync_project_colour(
    project: &mut ConfigMap,
    slot: usize,
    colour: Option<&str>,
    new_name: &str,
    old_name: &str,
) {
    if let Some(colour) = colour {
        let mut colours = strings(project, "filament_colour");
        if slot < colours.len() {
            colours[slot] = colour.to_owned();
            set_strings(project, "filament_colour", colours);
        }
        let mut multi = strings(project, "filament_multi_colour");
        if slot < multi.len() {
            multi[slot] = colour.to_owned();
            set_strings(project, "filament_multi_colour", multi);
        }
    } else if new_name != old_name {
        let seed = strings(project, "filament_colour")
            .into_iter()
            .next()
            .unwrap_or_default();
        if !seed.is_empty() {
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
    let mut colour_types = strings(project, "filament_colour_type");
    if slot < colour_types.len() {
        colour_types[slot] = "1".to_owned();
        set_strings(project, "filament_colour_type", colour_types);
    }
}

pub(super) fn apply_full_entry(
    entry: &PublishedMaterialEntry,
    slot: usize,
    recv_config: ConfigMap,
    state: &mut MaterialState<'_>,
) {
    let dedup_key = format!(
        "{}\x1f{}\x1f{}",
        entry.setting_id, entry.preset_name, entry.filament_id
    );
    if let Some((name, config)) = state.full_dedup.get(&dedup_key) {
        let old = state.slots[slot].clone();
        state.slots[slot] = name.clone();
        state.filaments[slot] = config.clone();
        state
            .replacements
            .push(format!("slot {slot}: {old} -> {name}"));
        return;
    }
    let mut new_cfg = recv_config;
    for key in &entry.full_keys {
        copy_full_key(&mut new_cfg, slot, key, state.payload);
    }
    if entry.publish_color && !entry.color.is_empty() {
        set_strings(&mut new_cfg, "filament_colour", vec![entry.color.clone()]);
    }
    super::super::keys::make_publish_universal_raw(&mut new_cfg);
    let exists = |name: &str| {
        state.slots.iter().any(|slot| slot == name)
            || state
                .records
                .iter()
                .chain(state.extra_records.iter())
                .any(|record| record.name == name)
    };
    let new_name = uniquify(&detached_base_name(entry), &exists);
    set_strings(&mut new_cfg, "filament_settings_id", vec![new_name.clone()]);
    let old = state.slots[slot].clone();
    state.slots[slot] = new_name.clone();
    state.filaments[slot] = new_cfg.clone();
    state
        .full_dedup
        .insert(dedup_key, (new_name.clone(), new_cfg.clone()));
    let mut record_raw = ProjectSettingsRaw::default();
    record_raw.extend(new_cfg.clone());
    state.extra_records.push(PresetRecord {
        name: new_name.clone(),
        version: "0.0.0.0".to_owned(),
        default: false,
        system: false,
        external: false,
        project_local: true,
        visible: true,
        dirty: false,
        filament_id: entry.filament_id.clone(),
        config: PresetConfig(record_raw),
    });
    state
        .replacements
        .push(format!("slot {slot}: {old} -> {new_name}"));
    let colour = (entry.publish_color && !entry.color.is_empty()).then_some(entry.color.as_str());
    sync_project_colour(state.project, slot, colour, &new_name, &old);
}
