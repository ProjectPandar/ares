//! `PresetBundle.cpp:6940-7520`: placement, growth, de-aliasing, project arrays
//! and the mixed-definition relocation helpers.

use std::collections::BTreeSet;

use crate::SliceError;
use crate::project::raw_settings::RawConfigValue;

use super::catalog::{
    best_candidate, exact_name_by_slot, first_visible, is_mixed_definition, referenced_elsewhere,
};
use super::keys::{normalize_filament_type, publish_base_key, publish_mixed_keys};
use super::overlay_materials::state::MaterialState;
use super::{ConfigMap, first_string, set_strings, strings};

pub(super) use super::overlay_relocate::{
    MAX_SLOTS, apply_mixed_config_relocations, apply_receiver_mix_relocations, material_label,
};

pub(super) use super::overlay_growth::default_colour;
use super::overlay_growth::{array_len, grow_list, num_physical_filaments, update_multi_material};

pub(super) fn place_materials(
    state: &mut MaterialState,
    receiver_printer: &ConfigMap,
) -> Result<(), SliceError> {
    let mixed_definitions = publish_mixed_keys();
    let has_published_entries = !state.entries.is_empty();
    let mut grow_target = 0usize;
    for entry in &state.entries {
        if entry.slot < 0 {
            continue;
        }
        if !is_mixed_definition(entry) && entry.slot as usize >= state.physical_capacity {
            continue;
        }
        grow_target = grow_target.max(entry.slot as usize + 1);
    }
    let mut physical_boundary = num_physical_filaments(&state.project);
    for entry in &state.entries {
        if entry.slot >= 0
            && !is_mixed_definition(entry)
            && ((entry.slot as usize) < state.slots.len()
                || (entry.slot as usize) < state.physical_capacity)
        {
            physical_boundary = physical_boundary.max(entry.slot as usize + 1);
        }
    }
    let mut next_free_slot = physical_boundary.max(state.slots.len());
    let mut any_mixed_relocated = false;
    let mut mixed_moves = Vec::new();
    let mut receiver_mix_moves = Vec::new();
    let mut swept = BTreeSet::new();
    for slot in 0..state.slots.len() {
        if slot == 0 || slot >= physical_boundary || !state.is_mixed(slot) {
            continue;
        }
        let dest = next_free_slot;
        next_free_slot += 1;
        swept.insert(slot);
        receiver_mix_moves.push((slot, dest));
        any_mixed_relocated = true;
        state.relocations.insert(slot, dest);
        state
            .replacements
            .push(format!("slot {slot} -> slot {dest}: mixed filament"));
    }
    let mut index = 0;
    while index < state.entries.len() {
        let entry = state.entries[index].clone();
        if entry.slot < 0 {
            index += 1;
            continue;
        }
        let slot = entry.slot as usize;
        let payload_mix = is_mixed_definition(&entry);
        let keep = if payload_mix {
            state.is_mixed(slot) && !swept.contains(&slot)
        } else {
            slot < state.slots.len() || slot < state.physical_capacity
        };
        if keep {
            index += 1;
            continue;
        }
        let label = material_label(&entry);
        if slot.max(next_free_slot) >= MAX_SLOTS {
            let reason = if payload_mix {
                "mixed filament definition: filament slot limit reached"
            } else {
                "filament slot limit reached"
            };
            state.skipped.push(format!("material:{label} ({reason})"));
            state.entries.remove(index);
            continue;
        }
        if !payload_mix && state.physical_capacity < 2 {
            state.skipped.push(format!(
                "material:{label} (the printer's filament limit is {})",
                state.physical_capacity
            ));
            state.entries.remove(index);
            continue;
        }
        let authored = slot;
        let dest = if payload_mix {
            slot.max(next_free_slot)
        } else {
            next_free_slot
        };
        next_free_slot = dest + 1;
        if payload_mix {
            if dest != authored {
                state.entries[index].slot = dest as i32;
                any_mixed_relocated = true;
                mixed_moves.push((authored, dest));
                state.relocations.insert(authored, dest);
                state
                    .replacements
                    .push(format!("slot {authored} -> slot {dest}: mixed filament"));
            }
        } else {
            state.entries[index].mixed_placeholder = true;
            any_mixed_relocated = true;
            if dest != authored {
                state.entries[index].slot = dest as i32;
                mixed_moves.push((authored, dest));
                state.relocations.insert(authored, dest);
            }
            state.replacements.push(if dest != authored {
                format!(
                    "slot {authored} -> slot {dest}: unassigned mixed filament (the printer's filament limit is {})",
                    state.physical_capacity
                )
            } else {
                format!(
                    "slot {dest}: unassigned mixed filament (the printer's filament limit is {})",
                    state.physical_capacity
                )
            });
        }
        index += 1;
    }
    if !mixed_moves.is_empty() {
        for key in mixed_definitions {
            apply_mixed_config_relocations(&mut state.payload, key, &mixed_moves);
        }
    }
    if has_published_entries {
        let num_filaments = array_len(&state.payload, "filament_colour");
        let target_slots =
            state
                .slots
                .len()
                .max(grow_target.min(num_filaments))
                .max(if any_mixed_relocated {
                    next_free_slot
                } else {
                    0
                });
        let published_slots = state
            .entries
            .iter()
            .filter(|entry| entry.slot >= 0)
            .map(|entry| entry.slot as usize)
            .collect::<BTreeSet<_>>();
        let mut virtual_gaps = BTreeSet::new();
        let exact = exact_name_by_slot(&state.entries, &state.catalog);
        state.exact_names = exact.clone();
        let resolved_name = |slot: i32| exact.get(&slot).cloned().unwrap_or_default();
        while state.slots.len() < target_slots {
            let new_slot = state.slots.len();
            if new_slot >= state.physical_capacity && !published_slots.contains(&new_slot) {
                virtual_gaps.insert(new_slot);
            }
            let initial = if published_slots.contains(&new_slot) && !state.slots.is_empty() {
                state.slots.last().cloned().unwrap_or_default()
            } else if !state.slots.is_empty() {
                state.slots.last().cloned().unwrap_or_default()
            } else {
                first_visible(&state.catalog, &state.slots, &state.records)
            };
            state.slots.push(initial.clone());
            state.ensure_config(&initial);
        }
        for slot in 1..state.slots.len() {
            if !published_slots.contains(&slot)
                || !referenced_elsewhere(&state.slots, &state.slots[slot], slot)
            {
                continue;
            }
            let writes_preset_keys = state.entries.iter().any(|entry| {
                entry.slot == slot as i32
                    && entry
                        .keys
                        .iter()
                        .any(|key| !mixed_definitions.contains(&publish_base_key(key)))
            });
            if !writes_preset_keys {
                continue;
            }
            let mut replacement = String::new();
            for entry in &state.entries {
                if entry.slot != slot as i32 {
                    continue;
                }
                let name = resolved_name(entry.slot);
                let (compat_score, compat_name) = best_candidate(
                    &state.catalog,
                    entry,
                    &name,
                    &state.slots,
                    usize::MAX,
                    true,
                    true,
                );
                let (any_score, any_name) = best_candidate(
                    &state.catalog,
                    entry,
                    &name,
                    &state.slots,
                    usize::MAX,
                    false,
                    true,
                );
                if compat_score >= 0 {
                    replacement = compat_name;
                } else if any_score >= 0 {
                    replacement = any_name;
                }
                break;
            }
            if replacement.is_empty() {
                let slot_family = state
                    .entries
                    .iter()
                    .find(|entry| entry.slot == slot as i32)
                    .map(|entry| {
                        if !entry.publish_type_value.is_empty() {
                            entry.publish_type_value.clone()
                        } else {
                            normalize_filament_type(&entry.filament_type)
                        }
                    })
                    .unwrap_or_default();
                for candidate in &state.catalog {
                    if !candidate.visible
                        || referenced_elsewhere(&state.slots, &candidate.name, usize::MAX)
                    {
                        continue;
                    }
                    if !slot_family.is_empty() {
                        let type_ = first_string(&candidate.config, "filament_type");
                        if normalize_filament_type(&type_) != slot_family {
                            continue;
                        }
                    }
                    replacement = candidate.name.clone();
                    break;
                }
            }
            if replacement.is_empty() {
                continue;
            }
            let aliased = state.slots[slot].clone();
            state.slots[slot] = replacement.clone();
            state.ensure_config(&replacement);
            state.material_applied = true;
            state
                .replacements
                .push(format!("slot {slot}: {aliased} -> {replacement}"));
        }
        let old_colour_count = array_len(&state.project, "filament_colour");
        for (key, fill) in [
            ("filament_colour", ""),
            ("filament_multi_colour", ""),
            ("filament_colour_type", ""),
            ("filament_map", "1"),
            ("filament_nozzle_map", "0"),
            ("filament_volume_map", "0"),
            ("filament_is_mixed", "0"),
            ("filament_mixed_components", ""),
            ("filament_mixed_sublayer_ratios", ""),
            ("filament_mixed_gradient", "0"),
            ("filament_mixed_gradient_range", ""),
            ("filament_mixed_gradient_curve", ""),
            ("filament_mixed_gradient_per_part", "0"),
        ] {
            grow_list(
                &mut state.project,
                key,
                target_slots,
                RawConfigValue::Text(fill.to_owned()),
            );
        }
        for slot in old_colour_count..target_slots {
            let mut seed = state
                .entries
                .iter()
                .find(|entry| {
                    entry.slot == slot as i32 && entry.publish_color && !entry.color.is_empty()
                })
                .map(|entry| entry.color.clone())
                .unwrap_or_default();
            if seed.is_empty()
                && let Some(name) = state.slots.get(slot)
            {
                seed = strings(&state.stored_config(name), "filament_colour")
                    .into_iter()
                    .next()
                    .unwrap_or_default();
            }
            if seed.is_empty() {
                seed = default_colour();
            }
            let mut colours = strings(&state.project, "filament_colour");
            if slot < colours.len() {
                colours[slot] = seed.clone();
                set_strings(&mut state.project, "filament_colour", colours);
            }
            let mut multi = strings(&state.project, "filament_multi_colour");
            if slot < multi.len() {
                multi[slot] = seed;
                set_strings(&mut state.project, "filament_multi_colour", multi);
            }
            let mut types = strings(&state.project, "filament_colour_type");
            if slot < types.len() {
                types[slot] = "1".to_owned();
                set_strings(&mut state.project, "filament_colour_type", types);
            }
        }
        update_multi_material(state, receiver_printer);
        state.edited_survives_load =
            state.slots.is_empty() || state.slots.first() == Some(&state.edited_name);
        apply_receiver_mix_relocations(&mut state.project, &receiver_mix_moves);
        for entry in &state.entries {
            if entry.slot >= 0 && (is_mixed_definition(entry) || entry.mixed_placeholder) {
                state.mixed_final.insert(entry.slot as usize);
            }
        }
        for slot in 0..state.slots.len() {
            if state.is_mixed(slot) {
                state.mixed_final.insert(slot);
            }
        }
        for gap in &virtual_gaps {
            state.mixed_final.insert(*gap);
        }
        state.virtual_gaps = virtual_gaps;
    }
    Ok(())
}
