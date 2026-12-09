use crate::{FilamentSlotState, SliceError};

use super::{invalid, missing, presets::Presets};

pub(super) fn finalize(
    slots: &mut FilamentSlotState,
    (nozzles, minimum): (usize, usize),
    presets: &Presets<'_>,
    multi: Vec<Vec<String>>,
) -> Result<(), SliceError> {
    if slots.filament_multi_colour.is_empty() && !multi.is_empty() {
        return Err(invalid("cannot grow an empty stored multi-colour option"));
    }
    slots.filament_multi_colour = multi
        .into_iter()
        .enumerate()
        .map(|(index, colours)| {
            if colours.is_empty() {
                slots
                    .filament_colour
                    .get(index)
                    .cloned()
                    .unwrap_or_default()
            } else {
                colours.join(" ")
            }
        })
        .collect();
    if slots.filaments.len() < minimum {
        for preset in &mut slots.filaments {
            *preset = presets.name_for_padding(preset).to_owned();
        }
        let last = slots
            .filaments
            .last()
            .map_or_else(|| presets.first_visible().to_owned(), Clone::clone);
        slots.filaments.resize(minimum, last);
    }
    resize(slots, nozzles)
}

fn resize(slots: &mut FilamentSlotState, nozzles: usize) -> Result<(), SliceError> {
    let count = slots.filaments.len();
    let old_nozzles = slots.flush_multiplier.len();
    if old_nozzles == 0 {
        return Err(invalid("flush multiplier must be nonempty"));
    }
    let old_size = slots.flush_volumes_matrix.len();
    if old_size == nozzles * count * count {
        slots.flush_multiplier.resize(nozzles, 1.0);
        return Ok(());
    }
    let old_count = (old_size / old_nozzles).isqrt();
    if slots.flush_volumes_vector.len().is_multiple_of(2)
        && old_size == old_nozzles * old_count * old_count
    {
        return slots.resize_flush(count, nozzles, Some);
    }
    // PresetBundle.cpp:8624-8665 keeps the floor-square stride and resizes the vector in pairs.
    slots.flush_multiplier.resize(nozzles, 1.0);
    resize_pairs(&mut slots.flush_volumes_vector, count * 2);
    let mut matrix = Vec::with_capacity(nozzles * count * count);
    for nozzle in 0..nozzles {
        for from in 0..count {
            for to in 0..count {
                matrix.push(cell(slots, (old_nozzles, old_count), (nozzle, from, to))?);
            }
        }
    }
    slots.flush_volumes_matrix = matrix;
    Ok(())
}

fn resize_pairs(volumes: &mut Vec<f64>, target: usize) {
    while volumes.len() < target {
        volumes.push(if volumes.len() > 1 { volumes[0] } else { 140.0 });
        volumes.push(volumes.get(1).copied().unwrap_or(140.0));
    }
    while volumes.len() > target {
        volumes.truncate(volumes.len() - 2);
    }
}

fn cell(
    slots: &FilamentSlotState,
    (old_nozzles, old_count): (usize, usize),
    (nozzle, from, to): (usize, usize, usize),
) -> Result<f64, SliceError> {
    if nozzle < old_nozzles && from < old_count && to < old_count {
        return Ok(slots.flush_volumes_matrix[(nozzle * old_count + from) * old_count + to]);
    }
    if from == to {
        return Ok(0.0);
    }
    let volume = |index| {
        slots
            .flush_volumes_vector
            .get(index)
            .copied()
            .ok_or_else(|| missing("flush volumes", index))
    };
    Ok(volume(2 * from)? + volume(2 * to + 1)?)
}
