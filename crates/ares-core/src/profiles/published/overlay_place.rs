//! `PresetBundle.cpp:6940-7338`: slot growth, capacity placeholders and
//! mixed-definition placement for published material entries.

use std::collections::{BTreeMap, BTreeSet};

use crate::profiles::PresetSelection;
use crate::profiles::project_selection::PresetRecord;
use crate::{PublishedConfig, PublishedMaterialEntry};

use super::keys::{is_mixed_key, publish_base_key};
use super::{ConfigMap, first_string, raw_map};

use super::overlay_growth::{array_len, grow_project, is_mixed_slot, material_label, move_cell};

pub(super) const MAX_SLOTS: usize = 32;

pub(super) struct Placement {
    pub payload: ConfigMap,
    pub entries: Vec<PublishedMaterialEntry>,
    pub records: Vec<PresetRecord>,
    pub physical_capacity: usize,
    pub mixed_final: BTreeSet<usize>,
    pub placeholders: BTreeSet<usize>,
    pub virtual_gaps: BTreeSet<usize>,
}

pub(super) struct PlacementInput<'a> {
    pub selection: &'a PresetSelection,
    pub receiver_printer: &'a ConfigMap,
    pub published: &'a PublishedConfig,
    pub slots: &'a mut Vec<String>,
    pub filaments: &'a mut Vec<ConfigMap>,
    pub project: &'a mut ConfigMap,
    pub skipped: &'a mut Vec<String>,
    pub replacements: &'a mut Vec<String>,
    pub relocations: &'a mut BTreeMap<usize, usize>,
}

pub(super) fn place_materials(input: PlacementInput<'_>) -> Option<Placement> {
    let PlacementInput {
        selection,
        receiver_printer,
        published,
        slots,
        filaments,
        project,
        skipped,
        replacements,
        relocations,
    } = input;
    let mut payload = raw_map(&published.config);
    let mut entries = published.material_keys.clone();
    let records = selection.filament.records.as_ref().clone();
    let is_mixed_definition = |entry: &PublishedMaterialEntry| {
        entry
            .keys
            .iter()
            .any(|key| is_mixed_key(publish_base_key(key)))
    };
    let has_entries = entries.iter().any(|entry| entry.slot >= 0);
    if !has_entries {
        return None;
    }
    let single_se = first_string(receiver_printer, "single_extruder_multi_material");
    let single_se = !matches!(single_se.as_str(), "0" | "false" | "False");
    let physical_capacity = if single_se {
        MAX_SLOTS
    } else {
        array_len(receiver_printer, "nozzle_diameter").max(1)
    };
    let mut grow_target = 0usize;
    for entry in &entries {
        if entry.slot < 0 {
            continue;
        }
        if !is_mixed_definition(entry) && entry.slot as usize >= physical_capacity {
            continue;
        }
        grow_target = grow_target.max(entry.slot as usize + 1);
    }
    let mut physical_boundary = slots
        .iter()
        .enumerate()
        .filter(|(index, _)| !is_mixed_slot(project, *index))
        .map(|(index, _)| index + 1)
        .max()
        .unwrap_or(0);
    for entry in &entries {
        if entry.slot >= 0
            && !is_mixed_definition(entry)
            && ((entry.slot as usize) < slots.len() || (entry.slot as usize) < physical_capacity)
        {
            physical_boundary = physical_boundary.max(entry.slot as usize + 1);
        }
    }
    let mut next_free_slot = physical_boundary.max(slots.len());
    let mut swept = BTreeSet::new();
    let mut any_mixed_relocated = false;
    let mixed_arrays = [
        "filament_is_mixed",
        "filament_mixed_components",
        "filament_mixed_sublayer_ratios",
        "filament_mixed_gradient",
        "filament_mixed_gradient_range",
        "filament_mixed_gradient_curve",
        "filament_mixed_gradient_per_part",
    ];
    for slot in 0..slots.len() {
        if slot == 0 || slot >= physical_boundary || !is_mixed_slot(project, slot) {
            continue;
        }
        let dest = next_free_slot;
        next_free_slot += 1;
        swept.insert(slot);
        for key in mixed_arrays {
            move_cell(project, key, slot, dest);
        }
        if dest < slots.len() {
            slots.swap(slot, dest);
        }
        relocations.insert(slot, dest);
        replacements.push(format!("slot {slot} -> slot {dest}: mixed filament"));
        any_mixed_relocated = true;
    }
    let mut placeholders = BTreeSet::new();
    let mut virtual_gaps = BTreeSet::new();
    for (entry_index, entry) in entries.clone().into_iter().enumerate() {
        if entry.slot < 0 {
            continue;
        }
        let slot = entry.slot as usize;
        let payload_mix = is_mixed_definition(&entry);
        let keep = if payload_mix {
            is_mixed_slot(project, slot) && !swept.contains(&slot)
        } else {
            slot < slots.len() || slot < physical_capacity
        };
        if keep {
            continue;
        }
        let dest_candidate = if payload_mix {
            slot.max(next_free_slot)
        } else {
            next_free_slot
        };
        if dest_candidate >= MAX_SLOTS {
            let label = material_label(&entry);
            let reason = if payload_mix {
                "mixed filament definition: filament slot limit reached"
            } else {
                "filament slot limit reached"
            };
            skipped.push(format!("material:{label} ({reason})"));
            entries[entry_index].slot = -1;
            continue;
        }
        if !payload_mix && physical_capacity < 2 {
            let label = material_label(&entry);
            skipped.push(format!(
                "material:{label} (the printer's filament limit is {physical_capacity})"
            ));
            entries[entry_index].slot = -1;
            continue;
        }
        let dest = dest_candidate;
        next_free_slot = dest + 1;
        if payload_mix {
            entries[entry_index].slot = dest as i32;
            if dest == slot {
                continue;
            }
            for key in mixed_arrays {
                move_cell(&mut payload, key, slot, dest);
            }
            relocations.insert(slot, dest);
            replacements.push(format!("slot {slot} -> slot {dest}: mixed filament"));
            any_mixed_relocated = true;
        } else {
            entries[entry_index].slot = dest as i32;
            placeholders.insert(dest);
            relocations.insert(slot, dest);
            replacements.push(if dest != slot {
                format!("slot {slot} -> slot {dest}: unassigned mixed filament (the printer's filament limit is {physical_capacity})")
            } else {
                format!("slot {dest}: unassigned mixed filament (the printer's filament limit is {physical_capacity})")
            });
        }
    }
    let published_filaments = array_len(&payload, "filament_colour");
    let target_slots = slots
        .len()
        .max(grow_target.min(published_filaments))
        .max(if any_mixed_relocated {
            next_free_slot
        } else {
            0
        })
        .max(placeholders.iter().max().map_or(0, |slot| slot + 1));
    let last_preset = slots
        .last()
        .cloned()
        .or_else(|| {
            records
                .iter()
                .find(|record| !record.default)
                .map(|record| record.name.clone())
        })
        .unwrap_or_default();
    while slots.len() < target_slots {
        let slot = slots.len();
        if slot >= physical_capacity
            && !published
                .material_keys
                .iter()
                .any(|entry| entry.slot == slot as i32)
        {
            virtual_gaps.insert(slot);
        }
        slots.push(last_preset.clone());
        filaments.push(
            records
                .iter()
                .find(|record| record.name == last_preset)
                .map_or_else(ConfigMap::new, |record| record.config.0.as_map().clone()),
        );
    }
    grow_project(
        project,
        target_slots,
        slots,
        &published.material_keys,
        &records,
    );
    let mut mixed_final: BTreeSet<usize> = (0..slots.len())
        .filter(|slot| is_mixed_slot(project, *slot))
        .collect();
    for entry in &entries {
        if entry.slot >= 0
            && (is_mixed_definition(entry) || placeholders.contains(&(entry.slot as usize)))
        {
            mixed_final.insert(entry.slot as usize);
        }
    }
    for gap in &virtual_gaps {
        mixed_final.insert(*gap);
    }
    Some(Placement {
        payload,
        entries,
        records,
        physical_capacity,
        mixed_final,
        placeholders,
        virtual_gaps,
    })
}
