use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;

use super::super::catalog::{CandidateSearch, is_mixed_definition};
use super::super::keys::{normalize_filament_type, publish_base_key, publish_mixed_keys};
use super::super::overlay_place::material_label;
use super::super::overlay_slot::{SlotKeyContext, apply_slot_keys};
use super::super::{first_string, set_strings, strings};
use super::full::apply_full_entry;
use super::state::MaterialState;
use crate::SliceError;
use crate::project_slice::gcode_emit::wipe_tower_estimate::parse_mixed_components;

fn mixed_error(
    state: &MaterialState<'_>,
    entry: &PublishedMaterialEntry,
    slot: usize,
) -> Option<&'static str> {
    let Some(RawConfigValue::List(cells)) = state.payload.get("filament_mixed_components") else {
        return None;
    };
    if entry.slot < 0 || slot >= cells.len() {
        return None;
    }
    let text = cells[slot].token().unwrap_or_default();
    let parsed = parse_mixed_components(&text);
    if parsed.len() < 2 {
        return Some("needs at least two components");
    }
    let invalid = parsed.iter().any(|component| {
        *component < 1
            || *component as usize > state.slots.len()
            || state.mixed_final.contains(&(*component as usize - 1))
    });
    invalid.then_some("components reference missing slots")
}

fn apply_colour(state: &mut MaterialState<'_>, entry: &PublishedMaterialEntry, slot: usize) {
    if !entry.publish_color || entry.color.is_empty() {
        return;
    }
    if !is_mixed_definition(entry) {
        let config = state.write_config(slot);
        let mut colours = strings(config, "filament_colour");
        if colours.is_empty() {
            colours.push(entry.color.clone());
        } else {
            colours[0] = entry.color.clone();
        }
        set_strings(config, "filament_colour", colours);
        state.material_applied = true;
    }
    state.set_project_colour(slot, &entry.color);
}

fn apply_type_gate<'a>(
    state: &mut MaterialState<'a>,
    entry: &PublishedMaterialEntry,
    slot: usize,
    label: &str,
    is_payload_mix: bool,
) -> Result<bool, SliceError> {
    if !entry.publish_type || entry.publish_type_value.is_empty() {
        return Ok(true);
    }
    let effective = state.effective_config(slot);
    let recv_type = first_string(&effective, "filament_type");
    if normalize_filament_type(&recv_type) == entry.publish_type_value {
        return Ok(true);
    }
    let resolved = state
        .exact_names
        .get(&entry.slot)
        .cloned()
        .unwrap_or_default();
    let search = CandidateSearch {
        candidates: &state.catalog,
        entry,
        resolved_name: &resolved,
        slots: &state.slots,
        slot,
    };
    let (compat_score, compat_name) = search.find_best(true);
    let (any_score, any_name) = search.find_best(false);
    let (score, replacement) = if compat_score >= 0 {
        (compat_score, compat_name)
    } else {
        (any_score, any_name)
    };
    if replacement.is_empty() {
        for key in &entry.keys {
            state.skipped.push(format!("material:{label} ({key})"));
        }
        if is_payload_mix && !state.is_mixed(slot) {
            state.finalize_placeholder(slot);
            state.replacements.push(format!(
                "slot {slot}: mixed filament definition could not be imported"
            ));
        }
        return Ok(false);
    }
    let old = state.slots[slot].clone();
    state.slots[slot] = replacement.clone();
    state.ensure_config(&replacement)?;
    state.material_applied = true;
    let substitute =
        score < 2 && (!entry.filament_id.is_empty() || !entry.filament_vendor.is_empty());
    state.replacements.push(if substitute {
        format!("slot {slot}: {old} -> {replacement} (substitute)")
    } else {
        format!("slot {slot}: {old} -> {replacement}")
    });
    Ok(true)
}

fn apply_slot_values<'a>(
    state: &mut MaterialState<'a>,
    entry: &PublishedMaterialEntry,
    slot: usize,
    label: &str,
) {
    let mixed_keys = publish_mixed_keys();
    let mut preset_keys = Vec::new();
    for key in &entry.keys {
        let base = publish_base_key(key);
        if !mixed_keys.contains(&base) {
            preset_keys.push(key.clone());
            continue;
        }
        let applied = match state.payload.get(base) {
            Some(RawConfigValue::List(src_items))
                if entry.slot >= 0 && (entry.slot as usize) < src_items.len() =>
            {
                match state.project.get_mut(base) {
                    Some(RawConfigValue::List(dst_items)) if slot < dst_items.len() => {
                        dst_items[slot] = src_items[entry.slot as usize].clone();
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        if applied {
            state.material_applied = true;
        } else {
            state.skipped.push(format!("material:{label} ({key})"));
        }
    }
    if preset_keys.is_empty() {
        return;
    }
    let target_name = state.slots[slot].clone();
    let use_edited = state.edited_survives_load && target_name == state.edited_name;
    if !use_edited
        && !state.configs.contains_key(&target_name)
        && state.ensure_config(&target_name).is_err()
    {
        return;
    }
    let mut target_config = if use_edited {
        std::mem::take(&mut state.edited_config)
    } else {
        state.configs.remove(&target_name).unwrap_or_default()
    };
    let mut context = SlotKeyContext {
        payload: &state.payload,
        skipped: &mut state.skipped,
        label,
    };
    let applied = apply_slot_keys(&mut target_config, entry, &preset_keys, &mut context);
    if applied {
        state.material_applied = true;
    }
    if use_edited {
        state.edited_config = target_config;
    } else {
        state.configs.insert(target_name, target_config);
    }
}

pub(super) fn apply_entries(state: &mut MaterialState<'_>) -> Result<(), SliceError> {
    let entries = state.entries.clone();
    for entry in &entries {
        if entry.slot < 0 || entry.slot as usize >= state.slots.len() {
            continue;
        }
        let slot = entry.slot as usize;
        if entry.mixed_placeholder {
            state.finalize_placeholder(slot);
            continue;
        }
        let recv_name = state.slots[slot].clone();
        let recv_exists = state.configs.contains_key(&recv_name)
            || (state.edited_survives_load && recv_name == state.edited_name);
        if !recv_exists {
            if is_mixed_definition(entry) && !state.is_mixed(slot) {
                state.finalize_placeholder(slot);
                state.replacements.push(format!(
                    "slot {slot}: mixed filament definition could not be imported"
                ));
            }
            continue;
        }
        let label = material_label(entry);
        let is_payload_mix = is_mixed_definition(entry);
        if is_payload_mix && let Some(error) = mixed_error(state, entry, slot) {
            state.skipped.push(format!(
                "material:{label} (mixed filament definition: {error})"
            ));
            if !state.is_mixed(slot) {
                state.finalize_placeholder(slot);
                state.replacements.push(format!(
                    "slot {slot}: mixed filament definition could not be imported ({error})"
                ));
            }
            continue;
        }
        if entry.full {
            apply_full_entry(state, entry, slot, &label);
            continue;
        }
        let apply_slot = apply_type_gate(state, entry, slot, &label, is_payload_mix)?;
        apply_colour(state, entry, slot);
        if apply_slot {
            apply_slot_values(state, entry, slot, &label);
        }
    }
    let gaps = state.virtual_gaps.clone();
    for gap in gaps {
        if !state.is_mixed(gap) {
            state.finalize_placeholder(gap);
            state.replacements.push(format!(
                "slot {gap}: unassigned mixed filament (the printer's filament limit is {})",
                state.physical_capacity
            ));
        }
    }
    Ok(())
}
