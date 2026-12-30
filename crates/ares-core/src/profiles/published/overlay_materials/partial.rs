use std::collections::BTreeSet;

use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;

use super::super::keys::{
    is_mixed_key, normalize_filament_type, publish_base_key, publish_mixed_keys,
};
use super::super::overlay_growth::{is_mixed_slot, material_label};
use super::super::overlay_slot::{
    SlotKeyContext, apply_slot_keys, candidate_score, finalize_placeholder, parse_components,
};
use super::super::{ConfigMap, first_string, set_strings, strings};
use super::full::apply_full_entry;
use super::state::MaterialState;

fn is_mixed_definition(entry: &PublishedMaterialEntry) -> bool {
    entry
        .keys
        .iter()
        .any(|key| is_mixed_key(publish_base_key(key)))
}

fn mixed_components_error(
    payload: &ConfigMap,
    slot: usize,
    slot_count: usize,
    mixed_final: &BTreeSet<usize>,
) -> Option<&'static str> {
    let components = strings(payload, "filament_mixed_components")
        .get(slot)
        .cloned()
        .unwrap_or_default();
    let parsed = parse_components(&components);
    if parsed.len() < 2 {
        return Some("needs at least two components");
    }
    let invalid = parsed.iter().any(|component| {
        *component == 0
            || *component as usize > slot_count
            || mixed_final.contains(&(*component as usize - 1))
    });
    invalid.then_some("components reference missing slots")
}

fn validate_mixed_entry(
    slot: usize,
    label: &str,
    is_payload_mix: bool,
    state: &mut MaterialState<'_>,
) -> bool {
    if !is_payload_mix {
        return true;
    }
    let error = mixed_components_error(state.payload, slot, state.slots.len(), state.mixed_final);
    let Some(error) = error else {
        return true;
    };
    state.skipped.push(format!(
        "material:{label} (mixed filament definition: {error})"
    ));
    if !is_mixed_slot(state.project, slot) {
        finalize_placeholder(state.project, slot, state.mixed_final);
        state.replacements.push(format!(
            "slot {slot}: mixed filament definition could not be imported ({error})"
        ));
    }
    false
}

fn find_replacement(
    entry: &PublishedMaterialEntry,
    slot: usize,
    state: &MaterialState<'_>,
) -> Option<(i32, String)> {
    let candidates = state
        .records
        .iter()
        .chain(state.extra_records.iter())
        .collect::<Vec<_>>();
    let referenced = |name: &str| {
        state
            .slots
            .iter()
            .enumerate()
            .any(|(index, slot_name)| index != slot && slot_name == name)
    };
    let scan = |visible_only: bool| -> Option<(i32, String)> {
        let mut best: Option<(i32, String)> = None;
        for candidate in &candidates {
            if candidate.default || (!candidate.visible && visible_only) {
                continue;
            }
            if referenced(&candidate.name) {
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
    scan(true).or_else(|| scan(false))
}

fn apply_type_gate(
    entry: &PublishedMaterialEntry,
    slot: usize,
    label: &str,
    is_payload_mix: bool,
    state: &mut MaterialState<'_>,
) -> bool {
    if !entry.publish_type || entry.publish_type_value.is_empty() {
        return true;
    }
    let effective = &state.filaments[slot];
    if normalize_filament_type(&first_string(effective, "filament_type"))
        == entry.publish_type_value
    {
        return true;
    }
    let Some((score, replacement)) = find_replacement(entry, slot, state) else {
        for key in &entry.keys {
            state.skipped.push(format!("material:{label} ({key})"));
        }
        if is_payload_mix && !is_mixed_slot(state.project, slot) {
            finalize_placeholder(state.project, slot, state.mixed_final);
            state.replacements.push(format!(
                "slot {slot}: mixed filament definition could not be imported"
            ));
        }
        return false;
    };
    let old = state.slots[slot].clone();
    state.slots[slot] = replacement.clone();
    let record = state
        .records
        .iter()
        .chain(state.extra_records.iter())
        .find(|candidate| candidate.name == replacement);
    state.filaments[slot] = record
        .map(|record| record.config.0.as_map().clone())
        .unwrap_or_default();
    let substitute =
        score < 2 && (!entry.filament_id.is_empty() || !entry.filament_vendor.is_empty());
    state.replacements.push(if substitute {
        format!("slot {slot}: {old} -> {replacement} (substitute)")
    } else {
        format!("slot {slot}: {old} -> {replacement}")
    });
    true
}

fn apply_colour(
    entry: &PublishedMaterialEntry,
    slot: usize,
    is_payload_mix: bool,
    state: &mut MaterialState<'_>,
) {
    if !entry.publish_color || entry.color.is_empty() {
        return;
    }
    if !is_payload_mix {
        set_strings(
            &mut state.filaments[slot],
            "filament_colour",
            vec![entry.color.clone()],
        );
    }
    let mut colours = strings(state.project, "filament_colour");
    if slot < colours.len() {
        colours[slot] = entry.color.clone();
        set_strings(state.project, "filament_colour", colours);
    }
    let mut multi = strings(state.project, "filament_multi_colour");
    if slot < multi.len() {
        multi[slot] = entry.color.clone();
        set_strings(state.project, "filament_multi_colour", multi);
    }
}

fn apply_partial_entry(
    entry: &PublishedMaterialEntry,
    slot: usize,
    label: &str,
    is_payload_mix: bool,
    state: &mut MaterialState<'_>,
) {
    if !apply_type_gate(entry, slot, label, is_payload_mix, state) {
        return;
    }
    apply_colour(entry, slot, is_payload_mix, state);
    let mixed_keys = publish_mixed_keys();
    let mut preset_keys = Vec::new();
    for key in &entry.keys {
        let base = publish_base_key(key);
        if !mixed_keys.contains(&base) {
            preset_keys.push(key.clone());
            continue;
        }
        let applied = match state.payload.get(base) {
            Some(RawConfigValue::List(src_items)) => match state.project.get_mut(base) {
                Some(RawConfigValue::List(dst_items))
                    if slot < dst_items.len() && slot < src_items.len() =>
                {
                    dst_items[slot] = src_items[slot].clone();
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if !applied {
            state.skipped.push(format!("material:{label} ({key})"));
        }
    }
    let mut context = SlotKeyContext {
        payload: state.payload,
        skipped: state.skipped,
        label,
    };
    apply_slot_keys(
        &mut state.filaments[slot],
        entry,
        &preset_keys,
        &mut context,
    );
}

pub(super) fn apply_entry(entry: &PublishedMaterialEntry, state: &mut MaterialState<'_>) {
    if entry.slot < 0 || entry.slot as usize >= state.slots.len() {
        return;
    }
    let slot = entry.slot as usize;
    if state.placeholders.remove(&slot) {
        finalize_placeholder(state.project, slot, state.mixed_final);
        return;
    }
    let label = material_label(entry);
    let is_payload_mix = is_mixed_definition(entry);
    if !validate_mixed_entry(slot, &label, is_payload_mix, state) {
        return;
    }
    let recv_config = state
        .records
        .iter()
        .chain(state.extra_records.iter())
        .find(|record| record.name == state.slots[slot])
        .map(|record| record.config.0.as_map().clone())
        .unwrap_or_else(|| state.filaments.get(slot).cloned().unwrap_or_default());
    if entry.full {
        apply_full_entry(entry, slot, recv_config, state);
    } else {
        apply_partial_entry(entry, slot, &label, is_payload_mix, state);
    }
}
