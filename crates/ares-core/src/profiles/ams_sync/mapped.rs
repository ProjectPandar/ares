use std::collections::BTreeMap;

use crate::{FilamentSlotState, SliceError};

use super::{AmsTrayMapping, missing, modes::resize_maps, prepare::Prepared, presets::Presets};

const MAX_APPEND_SLOTS: usize = 16;

pub(super) fn apply(
    state: &mut FilamentSlotState,
    prepared: &Prepared<'_>,
    mapping: &AmsTrayMapping,
    append_unmapped: bool,
    presets: &Presets<'_>,
) -> Result<Vec<Vec<String>>, SliceError> {
    let mut used = vec![false; prepared.raw.len()];
    let mut multi = assign(state, prepared, mapping, presets, &mut used)?;
    // PresetBundle.cpp:4907-4927 checks the raw index only for loaded trays.
    let first_without_payload = prepared.slots.len();
    if let Some(offset) = prepared
        .raw
        .iter()
        .skip(first_without_payload)
        .position(|raw| !raw.loaded())
    {
        return Err(missing("prepared tray", first_without_payload + offset));
    }
    if append_unmapped {
        append(state, prepared, presets, &used, &mut multi)?;
    }
    resize_maps(state);
    Ok(multi)
}

fn assign(
    state: &mut FilamentSlotState,
    prepared: &Prepared<'_>,
    mapping: &AmsTrayMapping,
    presets: &Presets<'_>,
    used: &mut [bool],
) -> Result<Vec<Vec<String>>, SliceError> {
    let mut multi = Vec::with_capacity(state.filament_colour.len());
    for (index, colour) in state.filament_colour.iter_mut().enumerate() {
        let slot = mapping
            .get(&(index as i32))
            .and_then(|reference| prepared.raw_index(reference))
            .and_then(|raw| {
                used[raw] = true;
                prepared.slots.get(raw)
            });
        let Some(slot) = slot else {
            multi.push(vec![colour.clone()]);
            continue;
        };
        let colour_type = state
            .filament_colour_type
            .get_mut(index)
            .ok_or_else(|| missing("colour type", index))?;
        let previous = state
            .filaments
            .get_mut(index)
            .ok_or_else(|| missing("preset", index))?;
        colour.clone_from(&slot.colour);
        colour_type.clone_from(&slot.colour_type);
        *previous = presets.retain_name(previous, &slot.preset).to_owned();
        multi.push(slot.multi_colour.clone());
    }
    Ok(multi)
}

fn append(
    state: &mut FilamentSlotState,
    prepared: &Prepared<'_>,
    presets: &Presets<'_>,
    used: &[bool],
    multi: &mut Vec<Vec<String>>,
) -> Result<(), SliceError> {
    for ((raw, slot), used) in prepared.raw.iter().zip(&prepared.slots).zip(used) {
        if state.filaments.len() >= MAX_APPEND_SLOTS {
            break;
        }
        if *used
            || !raw.loaded()
            || already_selected(state, presets, &slot.preset, &raw.filament_colour)?
        {
            continue;
        }
        // The append record takes the raw colour and does not stage the prepared colour type.
        state.filaments.push(slot.preset.clone());
        state.filament_colour.push(raw.filament_colour.clone());
        state.filament_colour_type.push(String::new());
        multi.push(slot.multi_colour.clone());
    }
    Ok(())
}

fn already_selected(
    state: &FilamentSlotState,
    presets: &Presets<'_>,
    picked: &str,
    colour: &str,
) -> Result<bool, SliceError> {
    for (index, name) in state.filaments.iter().enumerate() {
        if presets.retain_name(name, picked) == name
            && state
                .filament_colour
                .get(index)
                .ok_or_else(|| missing("colour", index))?
                == colour
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn same_tray_groups(mapping: &AmsTrayMapping) -> Vec<Vec<i32>> {
    let mut grouped = BTreeMap::<_, Vec<i32>>::new();
    for (slot, reference) in mapping {
        if !reference.ams_id.is_empty() && !reference.slot_id.is_empty() {
            grouped.entry(reference).or_default().push(*slot);
        }
    }
    let mut groups: Vec<_> = grouped
        .into_values()
        .filter(|slots| slots.len() > 1)
        .collect();
    groups.sort_unstable_by_key(|slots| slots[0]);
    groups
}
