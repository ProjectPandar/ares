//! `ToolOrdering::collect_extruder_statistics` priming order.

use super::LayerTools;

/// `ToolOrdering.cpp:962-972`: count each distinct extruder of the layer
/// once (dedup on a reused scratch buffer, then bump the presence counts).
pub(super) fn count_layer_extruders(distinct: &mut Vec<usize>, counts: &mut [usize]) {
    distinct.sort_unstable();
    distinct.dedup();
    for extruder in distinct.iter().copied() {
        let index = if extruder < counts.len() { extruder } else { 0 };
        counts[index] += 1;
    }
}

/// `ToolOrdering::cal_most_used_extruder` (`ToolOrdering.cpp:955-981`):
/// per physical extruder (`filament_map[f] - 1`), count the layers it
/// appears on (distinct per layer); the highest index wins ties.
pub(super) fn most_used_extruder(
    layers: &[LayerTools],
    map: &[crate::OrcaInt],
    heads: usize,
) -> usize {
    let extruder_of = |filament: usize| -> usize {
        map.get(filament)
            .and_then(|id| id.0.checked_sub(1))
            .and_then(|slot| usize::try_from(slot).ok())
            .filter(|&slot| slot < heads)
            .unwrap_or(0)
    };
    let mut counts = vec![0usize; heads];
    let mut distinct = Vec::new();
    for layer in layers {
        distinct.clear();
        distinct.extend(layer.extruders.iter().map(|f| extruder_of(*f)));
        count_layer_extruders(&mut distinct, &mut counts);
    }
    let mut most_used = 0;
    for (extruder, count) in counts.iter().enumerate().skip(1) {
        if *count >= counts[most_used] {
            most_used = extruder;
        }
    }
    most_used
}

pub(super) fn collect(
    layers: &[LayerTools],
    prime_multi_material: bool,
) -> (Vec<usize>, Option<usize>) {
    let mut first = layers
        .iter()
        .find_map(|layer| layer.extruders.first().copied());
    let mut all = layers
        .iter()
        .flat_map(|layer| layer.extruders.iter().copied())
        .collect::<Vec<_>>();
    all.sort_unstable();
    all.dedup();
    if prime_multi_material && let Some(first_printing) = first {
        all.retain(|&tool| tool != first_printing);
        all.push(first_printing);
        first = all.first().copied();
    }
    (all, first)
}

pub(super) fn collect_last_layer_per_extruder(
    layers: &[LayerTools],
    all_extruders: &[usize],
) -> Vec<Option<f64>> {
    let mut last = vec![None; all_extruders.iter().copied().max().map_or(0, |id| id + 1)];
    for layer in layers {
        for &extruder in &layer.extruders {
            last[extruder] = Some(layer.print_z);
        }
    }
    last
}
