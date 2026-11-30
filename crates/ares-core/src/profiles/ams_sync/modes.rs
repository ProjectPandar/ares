use crate::{FilamentSlotState, SliceError};

use super::{
    AmsSyncState, AmsTrayMapping, missing,
    prepare::{Prepared, Slot},
    presets::Presets,
};

pub(super) fn overwrite(
    state: &mut AmsSyncState,
    prepared: &mut Prepared<'_>,
    presets: &Presets<'_>,
) -> Result<Vec<Vec<String>>, SliceError> {
    let slots = &mut state.slots;
    let replacement = if prepared.raw.iter().any(|raw| raw.filament_slot_placeholder) {
        let count = prepared.slots.len().max(slots.filaments.len());
        (0..count)
            .map(|index| placeholder_slot(slots, prepared, presets, index))
            .collect::<Result<_, _>>()?
    } else {
        let mut replacement = std::mem::take(&mut prepared.slots);
        for (slot, previous) in replacement.iter_mut().zip(&slots.filaments) {
            retain(slot, previous, presets);
        }
        replacement
    };
    slots.filaments.clear();
    slots.filament_colour.clear();
    slots.filament_colour_type.clear();
    let mut multi_colour = Vec::with_capacity(replacement.len());
    for slot in replacement {
        slots.filaments.push(slot.preset);
        slots.filament_colour.push(slot.colour);
        slots.filament_colour_type.push(slot.colour_type);
        multi_colour.push(slot.multi_colour);
    }
    resize_maps(slots);
    let count = slots.filament_colour_type.len();
    for selector in [
        &mut state.support_filament,
        &mut state.support_interface_filament,
    ] {
        if *selector as usize > count {
            *selector = 0;
        }
    }
    Ok(multi_colour)
}

fn placeholder_slot(
    slots: &FilamentSlotState,
    prepared: &Prepared<'_>,
    presets: &Presets<'_>,
    index: usize,
) -> Result<Slot, SliceError> {
    if prepared.raw.get(index).is_some_and(|tray| tray.loaded()) {
        let mut slot = prepared
            .slots
            .get(index)
            .ok_or_else(|| missing("prepared tray", index))?
            .clone();
        if let Some(previous) = slots.filaments.get(index) {
            retain(&mut slot, previous, presets);
        }
        return Ok(slot);
    }
    let Some(previous) = slots.filaments.get(index) else {
        return Ok(Slot::grey(presets.placeholder_preset()));
    };
    let colour = slots
        .filament_colour
        .get(index)
        .ok_or_else(|| missing("colour", index))?;
    let colour_type = slots
        .filament_colour_type
        .get(index)
        .ok_or_else(|| missing("colour type", index))?;
    Ok(Slot {
        preset: previous.clone(),
        colour: colour.clone(),
        colour_type: colour_type.clone(),
        multi_colour: vec![colour.clone()],
    })
}

fn retain(slot: &mut Slot, previous: &str, presets: &Presets<'_>) {
    if presets.retain_name(previous, &slot.preset) == previous {
        slot.preset = previous.to_owned();
    }
}

pub(super) fn resize_maps(slots: &mut FilamentSlotState) {
    slots.filament_map.resize(slots.filaments.len(), 1);
    slots.filament_volume_map.resize(slots.filaments.len(), 0);
}

pub(super) fn colour_only(
    slots: &mut FilamentSlotState,
    prepared: &Prepared<'_>,
    mapping: Option<&AmsTrayMapping>,
) -> Vec<Vec<String>> {
    let mut multi: Vec<_> = slots
        .filament_colour
        .iter()
        .enumerate()
        .map(|(index, primary)| {
            stored_multi_colour(slots.filament_multi_colour.get(index), primary)
        })
        .collect();
    let mut applied = false;
    if let Some(mapping) = mapping {
        for (index, (colour, multi)) in slots.filament_colour.iter_mut().zip(&mut multi).enumerate()
        {
            if let Some(slot) = mapping
                .get(&(index as i32))
                .and_then(|reference| prepared.raw_index(reference))
                .and_then(|raw| prepared.slots.get(raw))
            {
                applied |= apply_colour(colour, multi, slot);
            }
        }
    }
    if !applied {
        for ((colour, multi), slot) in slots
            .filament_colour
            .iter_mut()
            .zip(&mut multi)
            .zip(&prepared.slots)
        {
            apply_colour(colour, multi, slot);
        }
    }
    multi
}

fn stored_multi_colour(stored: Option<&String>, primary: &str) -> Vec<String> {
    // utils.cpp:1469-1478 uses getline, retaining internal empty fields but no final one.
    match stored.filter(|value| !value.is_empty()) {
        Some(value) => value.split_terminator(' ').map(str::to_owned).collect(),
        None => vec![primary.to_owned()],
    }
}

fn apply_colour(colour: &mut String, multi: &mut Vec<String>, slot: &Slot) -> bool {
    if slot.colour.is_empty() {
        return false;
    }
    colour.clone_from(&slot.colour);
    if slot.multi_colour.is_empty() {
        *multi = vec![slot.colour.clone()];
    } else {
        multi.clone_from(&slot.multi_colour);
    }
    true
}
