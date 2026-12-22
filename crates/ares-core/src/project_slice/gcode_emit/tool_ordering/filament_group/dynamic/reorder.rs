//! `ToolOrderUtils.cpp:1025–1494`: per-nozzle and cross-nozzle reorder.

use std::collections::{BTreeMap, BTreeSet};

use super::super::super::super::reorder::solve_order;
use super::super::context::Context;
use super::status::NozzleStatusRecorder;
use crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult;

fn base_reorder(
    filament_lists: &[usize],
    layer_filaments: &[Vec<usize>],
    matrix: &[Vec<f32>],
    custom: &BTreeMap<usize, Vec<usize>>,
    initial: Option<usize>,
) -> Vec<Vec<usize>> {
    let filament_sets = filament_lists.iter().copied().collect::<BTreeSet<_>>();
    let mut current_filament = initial.filter(|&id| id < matrix.len());
    let mut sequences = Vec::with_capacity(layer_filaments.len());
    for (layer, _) in layer_filaments.iter().enumerate() {
        if let Some(sequence) = custom.get(&layer) {
            let sequence = sequence
                .iter()
                .copied()
                .filter(|id| filament_sets.contains(id))
                .collect::<Vec<_>>();
            if let Some(&last) = sequence.last() {
                current_filament = Some(last);
            }
            sequences.push(sequence);
            continue;
        }
        let current = layer_filaments[layer]
            .iter()
            .copied()
            .filter(|id| filament_sets.contains(id))
            .collect::<Vec<_>>();
        let next = layer_filaments
            .get(layer + 1)
            .map_or_else(Vec::new, |layer| {
                layer
                    .iter()
                    .copied()
                    .filter(|id| filament_sets.contains(id))
                    .collect()
            });
        let sequence = solve_order(matrix, &current, &next, current_filament, false);
        if let Some(&last) = sequence.last() {
            current_filament = Some(last);
        }
        sequences.push(sequence);
    }
    sequences
}

pub(super) fn reorder_multi_nozzle(
    (filament_lists, layer_filaments): (&[usize], &[Vec<usize>]),
    group_result: &LayeredNozzleGroupResult,
    context: &Context,
    custom: &BTreeMap<usize, Vec<usize>>,
    initial_status: &NozzleStatusRecorder,
) -> Vec<Vec<usize>> {
    let mut nozzle_filament_groups = BTreeMap::<usize, BTreeSet<usize>>::new();
    let mut extruder_to_nozzle = BTreeMap::<usize, BTreeSet<usize>>::new();
    for &filament in filament_lists {
        let Some(nozzle) = group_result.nozzle_for_filament(filament, -1) else {
            continue;
        };
        nozzle_filament_groups
            .entry(nozzle.group_id)
            .or_default()
            .insert(filament);
        extruder_to_nozzle
            .entry(nozzle.extruder)
            .or_default()
            .insert(nozzle.group_id);
    }

    let mut custom_layer_sequences = BTreeMap::<usize, Vec<usize>>::new();
    for (layer, sequence) in custom {
        if layer < &layer_filaments.len() && !sequence.is_empty() {
            let filtered = sequence
                .iter()
                .copied()
                .filter(|id| layer_filaments[*layer].contains(id))
                .collect::<Vec<_>>();
            custom_layer_sequences.insert(*layer, filtered);
        }
    }

    let mut nozzle_sequences = BTreeMap::<usize, Vec<Vec<usize>>>::new();
    for (&nozzle_id, filaments) in &nozzle_filament_groups {
        if filaments.is_empty() {
            continue;
        }
        let extruder_id = extruder_to_nozzle
            .iter()
            .find_map(|(&extruder, nozzles)| nozzles.contains(&nozzle_id).then_some(extruder))
            .unwrap_or(0);
        let filament_vec = filaments.iter().copied().collect::<Vec<_>>();
        let matrix = &context.matrices[extruder_id];
        let initial = initial_status.filament_in_nozzle(nozzle_id as i32);
        let initial =
            (initial >= 0 && (initial as usize) < matrix.len()).then_some(initial as usize);
        let sequences = base_reorder(
            &filament_vec,
            layer_filaments,
            matrix,
            &custom_layer_sequences,
            initial,
        );
        nozzle_sequences.insert(nozzle_id, sequences);
    }

    let extruders = extruder_to_nozzle.keys().copied().collect::<Vec<_>>();
    if extruders.is_empty() {
        return layer_filaments.to_vec();
    }
    let nozzles_per_extruder = extruder_to_nozzle
        .iter()
        .map(|(&extruder, nozzles)| (extruder, nozzles.iter().copied().collect::<Vec<usize>>()))
        .collect::<BTreeMap<_, _>>();

    let get_extruder = |filament: usize| -> i32 {
        group_result
            .nozzle_for_filament(filament, -1)
            .map_or(-1, |nozzle| nozzle.extruder as i32)
    };
    let get_nozzle_idx = |filament: usize| -> i32 {
        let Some(nozzle) = group_result.nozzle_for_filament(filament, -1) else {
            return -1;
        };
        nozzles_per_extruder
            .get(&nozzle.extruder)
            .and_then(|nozzles| nozzles.iter().position(|&id| id == nozzle.group_id))
            .map_or(-1, |index| index as i32)
    };
    let initial = initial_status.current_extruder_id();
    let mut last_extruder = if initial >= 0 && initial < extruders.len() as i32 {
        initial
    } else {
        0
    };
    let max_extruder = *extruders.iter().max().expect("nonempty extruders");
    let mut last_nozzle = vec![0_i32; max_extruder + 1];
    for (ext_id, slot) in last_nozzle.iter_mut().enumerate() {
        let initial_nozzle = initial_status.nozzle_in_extruder(ext_id as i32);
        if let Some(nozzles) = nozzles_per_extruder.get(&ext_id)
            && let Some(index) = nozzles.iter().position(|&id| id as i32 == initial_nozzle)
        {
            *slot = index as i32;
        }
    }

    let mut sequences = vec![Vec::new(); layer_filaments.len()];
    for (layer, _) in layer_filaments.iter().enumerate() {
        if let Some(sequence) = custom_layer_sequences.get(&layer) {
            sequences[layer] = sequence.clone();
            let Some(&last) = sequence.last() else {
                continue;
            };
            last_extruder = get_extruder(last);
            let last_nozzle_len = last_nozzle.len();
            let updates = sequence.iter().filter_map(|&filament| {
                let index = usize::try_from(get_extruder(filament)).ok()?;
                (index < last_nozzle_len).then_some((index, filament))
            });
            for (index, filament) in updates {
                last_nozzle[index] = get_nozzle_idx(filament);
            }
            continue;
        }
        if last_extruder == -1 {
            last_extruder = 0;
        }
        let mut next_extruder = last_extruder;
        let mut next_nozzle = last_nozzle.clone();
        let mut out = Vec::new();
        for step in 0..extruders.len() {
            let index = (last_extruder as usize + step) % extruders.len();
            let extruder_id = extruders[index];
            let Some(nozzles) = nozzles_per_extruder.get(&extruder_id) else {
                continue;
            };
            let mut has_sequence = false;
            if last_nozzle[extruder_id] == -1 {
                last_nozzle[extruder_id] = 0;
            }
            let fragments = (0..nozzles.len()).filter_map(|offset| {
                let nozzle_index = (last_nozzle[extruder_id] as usize + offset) % nozzles.len();
                let nozzle_id = nozzles[nozzle_index];
                nozzle_sequences
                    .get(&nozzle_id)
                    .and_then(|layers| layers.get(layer))
                    .filter(|fragment| !fragment.is_empty())
                    .map(|fragment| (nozzle_index, fragment))
            });
            for (nozzle_index, fragment) in fragments {
                has_sequence = true;
                next_nozzle[extruder_id] = nozzle_index as i32;
                out.extend_from_slice(fragment);
            }
            if has_sequence {
                next_extruder = extruder_id as i32;
            }
        }
        sequences[layer] = out;
        last_extruder = next_extruder;
        last_nozzle = next_nozzle;
    }
    sequences
}
