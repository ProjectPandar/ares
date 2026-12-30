//! `PresetBundle.cpp:6940-8037`: published material entries, type gate,
//! full detach, colour, slot growth/capacity and mixed definitions.

use std::collections::BTreeMap;

use crate::PublishedConfig;
use crate::profiles::project_selection::PresetRecord;
use crate::profiles::{PresetConfig, PresetSelection};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::keys::{
    is_mixed_key, is_structural_key, normalize_filament_type, publish_base_key,
    publish_material_base_name, publish_mixed_keys,
};
use super::{ConfigMap, first_string, set_strings, strings};

use super::overlay_growth::{is_mixed_slot, material_label};
use super::overlay_place::place_materials;
use super::overlay_slot::{
    apply_slot_keys, candidate_score, finalize_placeholder, is_vector_key, parse_components,
    uniquify,
};

pub(super) fn apply_materials(
    selection: &PresetSelection,
    receiver_printer: &ConfigMap,
    _receiver_project: &ConfigMap,
    published: &PublishedConfig,
    slots: &mut Vec<String>,
    filaments: &mut Vec<ConfigMap>,
    project: &mut ConfigMap,
    skipped: &mut Vec<String>,
    replacements: &mut Vec<String>,
    relocations: &mut BTreeMap<usize, usize>,
) {
    let Some(placement) = place_materials(
        selection,
        receiver_printer,
        published,
        slots,
        filaments,
        project,
        skipped,
        replacements,
        relocations,
    ) else {
        return;
    };
    let super::overlay_place::Placement {
        payload,
        entries,
        records,
        physical_capacity,
        mut mixed_final,
        placeholders,
        virtual_gaps,
    } = placement;
    let mut extra_records: Vec<PresetRecord> = Vec::new();
    let all_records = |records: &[PresetRecord], extra: &[PresetRecord]| {
        records
            .iter()
            .chain(extra.iter())
            .cloned()
            .collect::<Vec<_>>()
    };
    let mixed_keys = publish_mixed_keys();
    let is_mixed_definition = |entry: &crate::PublishedMaterialEntry| {
        entry
            .keys
            .iter()
            .any(|key| is_mixed_key(publish_base_key(key)))
    };
    let mut full_dedup: BTreeMap<String, (String, ConfigMap)> = BTreeMap::new();
    let mut placeholder_slots = placeholders.clone();
    for entry in &entries {
        if entry.slot < 0 || entry.slot as usize >= slots.len() {
            continue;
        }
        let slot = entry.slot as usize;
        if placeholder_slots.remove(&slot) {
            finalize_placeholder(project, slot, &mut mixed_final);
            continue;
        }
        let label = material_label(entry);
        let is_payload_mix = is_mixed_definition(entry);
        if is_payload_mix {
            let components = strings(&payload, "filament_mixed_components")
                .get(slot)
                .cloned()
                .unwrap_or_default();
            let parsed = parse_components(&components);
            let error = if parsed.len() < 2 {
                Some("needs at least two components")
            } else if parsed.iter().any(|component| {
                *component == 0
                    || *component as usize > slots.len()
                    || mixed_final.contains(&(*component as usize - 1))
            }) {
                Some("components reference missing slots")
            } else {
                None
            };
            if let Some(error) = error {
                skipped.push(format!(
                    "material:{label} (mixed filament definition: {error})"
                ));
                if !is_mixed_slot(project, slot) {
                    finalize_placeholder(project, slot, &mut mixed_final);
                    replacements.push(format!(
                        "slot {slot}: mixed filament definition could not be imported ({error})"
                    ));
                }
                continue;
            }
        }
        let recv_config = records
            .iter()
            .chain(extra_records.iter())
            .find(|record| record.name == slots[slot])
            .map(|record| record.config.0.as_map().clone())
            .unwrap_or_else(|| filaments.get(slot).cloned().unwrap_or_default());
        if entry.full {
            let dedup_key = format!(
                "{}\x1f{}\x1f{}",
                entry.setting_id, entry.preset_name, entry.filament_id
            );
            if let Some((name, config)) = full_dedup.get(&dedup_key) {
                let old = slots[slot].clone();
                slots[slot] = name.clone();
                filaments[slot] = config.clone();
                replacements.push(format!("slot {slot}: {old} -> {name}"));
                continue;
            }
            let mut new_cfg = recv_config;
            for key in &entry.full_keys {
                let base = publish_base_key(key);
                if is_structural_key(base)
                    || base == "filament_extruder_variant"
                    || base == "filament_self_index"
                {
                    continue;
                }
                let Some(src) = payload.get(base) else {
                    continue;
                };
                if !is_vector_key(base) {
                    continue;
                }
                let RawConfigValue::List(src_items) = src else {
                    continue;
                };
                super::overlay_growth::ensure_default_vector(&mut new_cfg, base);
                let Some(RawConfigValue::List(dst_items)) = new_cfg.get_mut(base) else {
                    continue;
                };
                if dst_items.is_empty() {
                    continue;
                }
                if crate::filament_options_with_variant().contains(&base) {
                    let columns = super::variant::columns_from_config_raw(&payload, slot);
                    if !columns.is_empty() && columns.iter().all(|column| *column < src_items.len())
                    {
                        *dst_items = columns
                            .iter()
                            .map(|column| src_items[*column].clone())
                            .collect();
                    }
                } else if slot < src_items.len() {
                    dst_items[0] = src_items[slot].clone();
                }
            }
            if entry.publish_color && !entry.color.is_empty() {
                set_strings(&mut new_cfg, "filament_colour", vec![entry.color.clone()]);
            }
            super::keys::make_publish_universal_raw(&mut new_cfg);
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
                slots.iter().any(|slot| slot == name)
                    || records
                        .iter()
                        .chain(extra_records.iter())
                        .any(|record| record.name == name)
            };
            let new_name = uniquify(&base_name, &exists);
            set_strings(&mut new_cfg, "filament_settings_id", vec![new_name.clone()]);
            let old = slots[slot].clone();
            slots[slot] = new_name.clone();
            filaments[slot] = new_cfg.clone();
            full_dedup.insert(dedup_key, (new_name.clone(), new_cfg.clone()));
            let mut record_raw = ProjectSettingsRaw::default();
            record_raw.extend(new_cfg.clone());
            extra_records.push(PresetRecord {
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
            replacements.push(format!("slot {slot}: {old} -> {new_name}"));
            if entry.publish_color && !entry.color.is_empty() {
                let mut colours = strings(project, "filament_colour");
                if slot < colours.len() {
                    colours[slot] = entry.color.clone();
                    set_strings(project, "filament_colour", colours);
                }
                let mut multi = strings(project, "filament_multi_colour");
                if slot < multi.len() {
                    multi[slot] = entry.color.clone();
                    set_strings(project, "filament_multi_colour", multi);
                }
            } else if new_name != old {
                let seed = strings(&new_cfg, "filament_colour")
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
            continue;
        }
        let mut effective = filaments[slot].clone();
        let mut apply_slot = true;
        if entry.publish_type && !entry.publish_type_value.is_empty() {
            let recv_type = first_string(&effective, "filament_type");
            if normalize_filament_type(&recv_type) != entry.publish_type_value {
                let candidates = all_records(&records, &extra_records);
                let referenced = |name: &str, except: usize| {
                    slots
                        .iter()
                        .enumerate()
                        .any(|(index, slot)| index != except && slot == name)
                };
                let scan = |visible_only: bool| -> Option<(i32, String)> {
                    let mut best: Option<(i32, String)> = None;
                    for candidate in &candidates {
                        if candidate.default || (!candidate.visible && visible_only) {
                            continue;
                        }
                        if referenced(&candidate.name, usize::MAX) {
                            continue;
                        }
                        let score = candidate_score(candidate, entry);
                        if score < 0 || (score < 3 && !candidate.visible) {
                            continue;
                        }
                        if best
                            .as_ref()
                            .is_none_or(|(best_score, _)| score > *best_score)
                        {
                            best = Some((score, candidate.name.clone()));
                        }
                    }
                    best
                };
                let chosen = scan(true).or_else(|| scan(false));
                if let Some((score, replacement)) = chosen {
                    let old = slots[slot].clone();
                    slots[slot] = replacement.clone();
                    let rec = candidates
                        .iter()
                        .find(|candidate| candidate.name == replacement);
                    effective = rec
                        .map(|record| record.config.0.as_map().clone())
                        .unwrap_or_default();
                    let substitute = score < 2
                        && (!entry.filament_id.is_empty() || !entry.filament_vendor.is_empty());
                    replacements.push(if substitute {
                        format!("slot {slot}: {old} -> {replacement} (substitute)")
                    } else {
                        format!("slot {slot}: {old} -> {replacement}")
                    });
                } else {
                    for key in &entry.keys {
                        skipped.push(format!("material:{label} ({key})"));
                    }
                    apply_slot = false;
                    if is_payload_mix && !is_mixed_slot(project, slot) {
                        finalize_placeholder(project, slot, &mut mixed_final);
                        replacements.push(format!(
                            "slot {slot}: mixed filament definition could not be imported"
                        ));
                    }
                }
            }
        }
        if entry.publish_color && !entry.color.is_empty() {
            if !is_payload_mix {
                set_strings(&mut effective, "filament_colour", vec![entry.color.clone()]);
            }
            let mut colours = strings(project, "filament_colour");
            if slot < colours.len() {
                colours[slot] = entry.color.clone();
                set_strings(project, "filament_colour", colours);
            }
            let mut multi = strings(project, "filament_multi_colour");
            if slot < multi.len() {
                multi[slot] = entry.color.clone();
                set_strings(project, "filament_multi_colour", multi);
            }
        }
        if apply_slot {
            let mut preset_keys = Vec::new();
            for key in &entry.keys {
                let base = publish_base_key(key);
                if mixed_keys.contains(&base) {
                    if let Some(RawConfigValue::List(src_items)) = payload.get(base)
                        && let Some(RawConfigValue::List(dst_items)) = project.get_mut(base)
                        && slot < dst_items.len()
                        && slot < src_items.len()
                    {
                        dst_items[slot] = src_items[slot].clone();
                        continue;
                    }
                    skipped.push(format!("material:{label} ({key})"));
                } else {
                    preset_keys.push(key.clone());
                }
            }
            apply_slot_keys(
                &mut effective,
                entry,
                &preset_keys,
                &payload,
                skipped,
                &label,
            );
        }
        filaments[slot] = effective;
    }
    for gap in virtual_gaps {
        if !is_mixed_slot(project, gap) {
            finalize_placeholder(project, gap, &mut mixed_final);
            replacements.push(format!("slot {gap}: unassigned mixed filament (the printer's filament limit is {physical_capacity})"));
        }
    }
}
