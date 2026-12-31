//! `ToolOrdering::reorder_extruders_for_minimum_flush_volume`.

mod groups;
mod solve;
pub(super) use solve::order as solve_order;

use std::collections::BTreeMap;

use super::{LayerTools, print_sequence};
use crate::options::flush_matrix::FlushTable;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{OrcaInt, ProcessToolChangeOrdering, ProjectSettings, SliceError, WipeTowerType};

pub(super) fn apply(
    layers: &mut [LayerTools],
    traversal: &PreparedPostClassicTraversal,
    seeded: bool,
) -> Result<(), SliceError> {
    if layers.is_empty() {
        return Ok(());
    }
    let settings = &traversal.resolved.views.full;
    let maps = current_maps(settings, traversal.resolved.is_bbl);
    let matrices = matrices(
        settings,
        settings.filament.gcode.filament_colour.0.len(),
        traversal.resolved.is_bbl,
    );
    let custom = custom(layers, traversal, seeded);
    groups::reorder(layers, &maps, &matrices, &custom);
    super::mixed::enforce_component_order(layers);
    Ok(())
}

fn current_maps(settings: &ProjectSettings, bbl: bool) -> Vec<usize> {
    let count = settings.filament.gcode.filament_colour.0.len();
    (0..count)
        .map(|id| {
            if bbl {
                settings
                    .project
                    .gcode
                    .filament_map
                    .0
                    .get(id)
                    .and_then(|value| value.0.checked_sub(1))
                    .and_then(|slot| usize::try_from(slot).ok())
                    .unwrap_or(0)
            } else {
                0
            }
        })
        .collect()
}

fn custom(
    layers: &[LayerTools],
    traversal: &PreparedPostClassicTraversal,
    seeded: bool,
) -> BTreeMap<usize, Vec<usize>> {
    let settings = &traversal.resolved.views.full;
    let print = &settings.project.print;
    let ranges = print_sequence::rows(
        print.other_layers_print_sequence_nums.0,
        &print.other_layers_print_sequence.0,
    );
    custom_sequences(layers, settings, &ranges, seeded)
}

pub(super) fn sequences_for_maps(
    layers: &[LayerTools],
    traversal: &PreparedPostClassicTraversal,
    seeded: bool,
    maps: Option<&[usize]>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    let settings = &traversal.resolved.views.full;
    let count = settings.filament.gcode.filament_colour.0.len();
    let maps = match maps {
        Some(maps) => maps.to_vec(),
        None => current_maps(settings, traversal.resolved.is_bbl),
    };
    let matrices = matrices(settings, count, traversal.resolved.is_bbl);
    let custom = custom(layers, traversal, seeded);
    Ok(groups::reorder_sequences(layers, &maps, &matrices, &custom))
}

fn matrices(settings: &ProjectSettings, count: usize, bbl: bool) -> Vec<Vec<Vec<f32>>> {
    let project = &settings.project.print;
    let printer = &settings.printer.gcode;
    let nozzles = project.nozzle_diameter.0.len();
    let use_matrix = (printer.purge_in_prime_tower.0 && printer.single_extruder_multi_material.0)
        || bbl
        || printer.wipe_tower_type == WipeTowerType::Type1;
    (0..nozzles)
        .map(|nozzle| nozzle_matrix(settings, count, nozzle, use_matrix))
        .collect()
}

fn nozzle_matrix(
    settings: &ProjectSettings,
    count: usize,
    nozzle: usize,
    use_matrix: bool,
) -> Vec<Vec<f32>> {
    let project = &settings.project.print;
    let multiplier = project
        .flush_multiplier
        .0
        .get(nozzle)
        .map_or(1.0, |value| value.0);
    let table = FlushTable::head(
        &project.flush_volumes_matrix.0,
        project.nozzle_diameter.0.len(),
        nozzle,
        count,
    );
    (0..count)
        .map(|row| {
            (0..count)
                .map(|column| {
                    let value = if use_matrix {
                        table.cell(row, column) as f32
                    } else {
                        settings.process.print.prime_volume.0 as f32
                    };
                    // C++ promotes the float matrix entry for its double multiplier.
                    (f64::from(value) * multiplier) as f32
                })
                .collect()
        })
        .collect()
}

pub(super) fn custom_sequences(
    layers: &[LayerTools],
    settings: &ProjectSettings,
    ranges: &[&[OrcaInt]],
    seeded: bool,
) -> BTreeMap<usize, Vec<usize>> {
    let process = &settings.process.print;
    let cyclic = (process.toolchange_ordering == ProcessToolChangeOrdering::Cyclic).then(|| {
        parse_cyclic_order(
            &process.toolchange_cyclic_order.0,
            settings.filament.gcode.filament_colour.0.len(),
        )
    });
    let mut custom = BTreeMap::new();
    for (index, layer) in layers.iter().enumerate() {
        if layer.extruders.is_empty() {
            continue;
        }
        if index == 0 && !seeded {
            // `ToolOrdering.cpp:2982`: an unseeded first layer returns the
            // first-layer filaments (optionally cyclic) before range lookup.
            let cyclic_first = cyclic
                .as_ref()
                .filter(|_| process.toolchange_cyclic_first_layer.0);
            let mut sequence = layer.extruders.clone();
            if let Some(order) = cyclic_first {
                sort_cyclic(&mut sequence, order);
            }
            custom.insert(index, sequence);
            continue;
        }
        let layer_number = index as i32 + 1;
        let row = ranges
            .iter()
            .copied()
            .rev()
            .find(|row| layer_number >= row[0].0 && layer_number <= row[1].0);
        if let Some(row) = row {
            let sequence = row[2..]
                .iter()
                .map(|id| (id.0 as u32).wrapping_sub(1) as usize)
                .filter(|id| layer.extruders.contains(id))
                .collect::<Vec<_>>();
            if !sequence.is_empty() {
                custom.insert(index, sequence);
            }
        } else if let Some(order) = &cyclic
            && (index != 0 || process.toolchange_cyclic_first_layer.0)
        {
            let mut sequence = layer.extruders.clone();
            sort_cyclic(&mut sequence, order);
            custom.insert(index, sequence);
        }
    }
    custom
}

fn parse_cyclic_order(text: &str, count: usize) -> Vec<usize> {
    let mut order = Vec::new();
    for id in text.split(',').filter_map(|token| {
        let value = token
            .trim_start_matches([' ', '\t', '\r', '\n', '\x0b', '\x0c'])
            .trim_end_matches([' ', '\t', '\r', '\n'])
            .parse::<i32>()
            .ok()?;
        usize::try_from(value).ok()?.checked_sub(1)
    }) {
        if id < count && !order.contains(&id) {
            order.push(id);
        }
    }
    order
}

fn sort_cyclic(sequence: &mut [usize], order: &[usize]) {
    sequence.sort_unstable_by_key(|id| {
        (
            order
                .iter()
                .position(|entry| entry == id)
                .unwrap_or(order.len()),
            *id,
        )
    });
}
