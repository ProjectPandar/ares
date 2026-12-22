//! `reorder_filaments_for_minimum_flush_volume_with_nozzle_map` (`ToolOrderUtils.cpp:1324–1494`).

use super::Context;
use std::collections::{BTreeMap, BTreeSet};

fn apply_custom(
    context: &Context,
    map: &[usize],
    sequence: &[usize],
    previous_nozzle: &mut [usize; 2],
    previous_extruder: &mut usize,
) {
    if let Some(&last) = sequence.last() {
        for &filament in sequence {
            let group = map[filament];
            let head = context.nozzle_groups[group].extruder;
            previous_nozzle[head] = group;
        }
        *previous_extruder = context.nozzle_groups[map[last]].extruder;
    }
}

pub(super) fn sequences(context: &Context, map: &[usize]) -> (i32, Vec<Vec<usize>>) {
    let mut by_extruder = BTreeMap::<usize, Vec<usize>>::new();
    let mut fragments = vec![Vec::new(); context.nozzle_groups.len()];
    let mut flush = 0;
    for nozzle in context
        .used
        .iter()
        .map(|&id| map[id])
        .collect::<BTreeSet<_>>()
    {
        let head = context.nozzle_groups[nozzle].extruder;
        by_extruder.entry(head).or_default().push(nozzle);
        let (cost, layers) = super::score_nozzle(context, map, nozzle, true);
        flush += cost;
        fragments[nozzle] = layers;
    }
    let extruders = by_extruder.keys().copied().collect::<Vec<_>>();
    if extruders.is_empty() {
        return (flush, context.layers.clone());
    }
    let custom_enabled = !context.manual_multi_nozzle && !context.auto_multi_nozzle;
    let mut previous_extruder = 0;
    let mut previous_nozzle = [0; 2];
    for (&head, nozzles) in &by_extruder {
        if let Some(position) = nozzles.iter().position(|&nozzle| {
            context
                .nozzle_status
                .get(&(context.nozzle_groups[nozzle].group_id as i32))
                .is_some_and(|&filament| filament >= 0)
        }) {
            previous_nozzle[head] = position;
        }
    }
    let mut sequences = Vec::with_capacity(context.layers.len());
    for (layer, _) in context.layers.iter().enumerate() {
        if let Some(custom) = context.custom.get(&layer).filter(|_| custom_enabled) {
            apply_custom(
                context,
                map,
                custom,
                &mut previous_nozzle,
                &mut previous_extruder,
            );
            sequences.push(custom.clone());
            continue;
        }
        let mut sequence = Vec::new();
        for step in 0..extruders.len() {
            let head = extruders[(previous_extruder + step) % extruders.len()];
            let nozzles = &by_extruder[&head];
            let start = nozzles
                .iter()
                .position(|&id| id == previous_nozzle[head])
                .unwrap_or(0);
            for nozzle in (0..nozzles.len())
                .map(|offset| nozzles[(start + offset) % nozzles.len()])
                .filter(|&nozzle| !fragments[nozzle][layer].is_empty())
            {
                sequence.extend_from_slice(&fragments[nozzle][layer]);
                previous_nozzle[head] = nozzle;
            }
        }
        if let Some(&last) = sequence.last() {
            previous_extruder = context.nozzle_groups[map[last]].extruder;
        }
        sequences.push(sequence);
    }
    (flush, sequences)
}
