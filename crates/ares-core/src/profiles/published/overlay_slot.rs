//! Per-slot published material helpers: candidate scoring, naming and keys.

use crate::PublishedMaterialEntry;
use std::collections::BTreeSet;

use crate::profiles::project_selection::PresetRecord;
use crate::project::raw_settings::RawConfigValue;

use super::keys::{
    is_structural_key, normalize_filament_type, publish_base_key, publish_key_index,
};
use super::variant::match_variant_raw;
use super::{ConfigMap, booleans, first_string, integers, set_booleans, strings};

pub(super) fn candidate_score(record: &PresetRecord, entry: &PublishedMaterialEntry) -> i32 {
    if !entry.preset_name.is_empty() && record.name == entry.preset_name {
        return 5;
    }
    if !entry.preset_name.is_empty() {
        let bare = entry
            .preset_name
            .split_once('@')
            .map_or(entry.preset_name.as_str(), |(bare, _)| bare)
            .trim_end();
        if !bare.is_empty() && record.name == bare {
            return 4;
        }
    }
    let config = record.config.0.as_map();
    let type_ = first_string(config, "filament_type");
    let vendor = first_string(config, "filament_vendor");
    if !entry.filament_id.is_empty() && record.filament_id == entry.filament_id {
        return 2;
    }
    let required = if !entry.publish_type_value.is_empty() {
        entry.publish_type_value.as_str()
    } else {
        ""
    };
    let required = if required.is_empty() {
        normalize_filament_type(&entry.filament_type)
    } else {
        required.to_owned()
    };
    if !required.is_empty() && normalize_filament_type(&type_) == required {
        if !entry.filament_vendor.is_empty() && vendor == entry.filament_vendor {
            return 1;
        }
        return 0;
    }
    -1
}

pub(super) fn uniquify(base: &str, exists: &impl Fn(&str) -> bool) -> String {
    if !exists(base) {
        return base.to_owned();
    }
    let first = format!("{base} (Published)");
    if !exists(&first) {
        return first;
    }
    for index in 2.. {
        let candidate = format!("{base} (Published {index})");
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

pub(super) fn parse_components(text: &str) -> Vec<u32> {
    text.split(',')
        .filter_map(|part| part.trim().parse::<u32>().ok())
        .collect()
}

pub(super) fn finalize_placeholder(
    project: &mut ConfigMap,
    slot: usize,
    mixed: &mut BTreeSet<usize>,
) {
    let mut flags = booleans(project, "filament_is_mixed");
    if slot < flags.len() {
        flags[slot] = true;
        set_booleans(project, "filament_is_mixed", flags);
    }
    mixed.insert(slot);
}

pub(super) struct SlotKeyContext<'a> {
    pub payload: &'a ConfigMap,
    pub skipped: &'a mut Vec<String>,
    pub label: &'a str,
}

pub(super) fn apply_slot_keys(
    target: &mut ConfigMap,
    entry: &PublishedMaterialEntry,
    keys: &[String],
    context: &mut SlotKeyContext<'_>,
) -> bool {
    let payload = context.payload;
    let skipped = &mut *context.skipped;
    let label = context.label;
    let mut applied = false;
    let target_snapshot = target.clone();
    let author_slot = entry.slot as usize;
    let self_index = integers(payload, "filament_self_index");
    let variants = strings(payload, "filament_extruder_variant");
    for key in keys {
        let base = publish_base_key(key);
        if is_structural_key(base) {
            continue;
        }
        if base == "filament_extruder_variant" || base == "filament_self_index" {
            continue;
        }
        let Some(src) = payload.get(base) else {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        };
        let RawConfigValue::List(src_items) = src else {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        };
        super::overlay_growth::ensure_default_vector(target, base);
        let Some(dst) = target.get_mut(base) else {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        };
        let RawConfigValue::List(dst_items) = dst else {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        };
        if dst_items.is_empty() {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        }
        let column = publish_key_index(key);
        if column.is_some() && !crate::filament_options_with_variant().contains(&base) {
            skipped.push(format!(
                "material:{label} ({key}, not a per-variant key on this build)"
            ));
            continue;
        }
        let Some(column) = column else {
            if author_slot >= src_items.len() {
                skipped.push(format!("material:{label} ({key})"));
                continue;
            }
            dst_items[0] = src_items[author_slot].clone();
            applied = true;
            continue;
        };
        if column >= self_index.len()
            || column >= variants.len()
            || self_index[column] - 1 != i64::from(entry.slot)
        {
            skipped.push(format!(
                "material:{label} ({key}, file column {column} does not belong to this slot)"
            ));
            continue;
        }
        if column >= src_items.len() {
            skipped.push(format!(
                "material:{label} ({key}, file column {column} is out of range)"
            ));
            continue;
        }
        let variant = &variants[column];
        let Some(local) = match_variant_raw(&target_snapshot, None, variant) else {
            skipped.push(format!(
                "material:{label} ({key}, variant \"{variant}\" not in receiver preset)"
            ));
            continue;
        };
        if local >= dst_items.len() {
            skipped.push(format!("material:{label} ({key})"));
            continue;
        }
        dst_items[local] = src_items[column].clone();
        applied = true;
    }
    applied
}

pub(super) fn is_vector_key(key: &str) -> bool {
    super::overlay::is_vector_key(key)
}
