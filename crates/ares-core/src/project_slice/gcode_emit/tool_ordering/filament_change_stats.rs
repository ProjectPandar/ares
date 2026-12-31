//! `ToolOrdering.cpp:212-258`: the three-mode filament change statistics the
//! preview Filament Grouping block compares (`ToolOrdering.cpp:3206-3290`).

use std::collections::BTreeMap;

use super::layered_group::LayeredNozzleGroupResult;
use crate::options::flush_matrix::FlushTable;
use crate::{ProjectPrimeVolumeMode, ProjectSettings};

pub(super) use crate::gcode_processor::{FilamentChangeStats, FilamentChangeStatsSet};

/// `ToolOrdering.cpp:1503-1527`: per-extruder flush matrices with the active
/// `flush_multiplier` (`ToolOrdering.cpp:1525-1545`).
pub(super) fn flush_matrices(settings: &ProjectSettings) -> Vec<Vec<Vec<f32>>> {
    let print = &settings.project.print;
    let heads = print.nozzle_diameter.0.len();
    let total = settings.filament.gcode.filament_colour.0.len();
    let multipliers = if print.prime_volume_mode == ProjectPrimeVolumeMode::Fast {
        &print.flush_multiplier_fast.0
    } else {
        &print.flush_multiplier.0
    };
    let values = &print.flush_volumes_matrix.0;
    (0..heads)
        .map(|head| {
            let multiplier = multipliers.get(head).map_or(1.0, |value| value.0);
            let table = FlushTable::head(values, heads, head, total);
            (0..total)
                .map(|row| {
                    (0..total)
                        .map(|column| {
                            let raw = table.cell(row, column) as f32;
                            (f64::from(raw) * multiplier) as f32
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
}

/// `calc_filament_change_info_by_toolorder` (`ToolOrdering.cpp:212-258`).
pub(super) fn calc(
    settings: &ProjectSettings,
    group_result: &LayeredNozzleGroupResult,
    flush_matrices: &[Vec<Vec<f32>>],
    layer_sequences: &[Vec<usize>],
) -> FilamentChangeStats {
    let densities = &settings.filament.gcode.filament_density.0;
    let density = |filament: usize| densities.get(filament).unwrap_or(&densities[0]).0;
    let mut flush_volume_per_filament = BTreeMap::<usize, i32>::new();
    let mut recorder = BTreeMap::<i32, i32>::new();
    let mut total_filament_change_count = 0;
    let mut total_flush_filament_change_count = 0;
    let mut total_filament_flush_weight = 0.0_f32;
    let mut old_filament_id: Option<usize> = None;
    for (layer_idx, sequence) in layer_sequences.iter().enumerate() {
        for &filament in sequence {
            let Some(nozzle) = group_result.nozzle_for_filament(filament, layer_idx as i32) else {
                continue;
            };
            let new_extruder_id = nozzle.extruder;
            let new_nozzle_id_in_extruder = nozzle.group_id as i32;
            let old_filament_id_in_nozzle = recorder.get(&new_nozzle_id_in_extruder).copied();
            let filament_in_nozzle_change =
                old_filament_id_in_nozzle.is_some_and(|old| old >= 0 && old as usize != filament);
            let filament_change = old_filament_id.is_some_and(|old| old != filament);
            if filament_in_nozzle_change {
                total_flush_filament_change_count += 1;
                let old = old_filament_id_in_nozzle.unwrap() as usize;
                let volume = flush_matrices
                    .get(new_extruder_id)
                    .and_then(|matrix| matrix.get(old))
                    .and_then(|row| row.get(filament))
                    .copied()
                    .unwrap_or(0.0);
                *flush_volume_per_filament.entry(filament).or_default() += volume as i32;
            }
            if filament_change {
                total_filament_change_count += 1;
            }
            old_filament_id = Some(filament);
            recorder.insert(new_nozzle_id_in_extruder, filament as i32);
        }
    }
    for (filament, volume) in flush_volume_per_filament {
        let weight = (density(filament) * 0.001 * f64::from(volume)) as f32;
        total_filament_flush_weight += weight;
    }
    FilamentChangeStats {
        filament_flush_weight: total_filament_flush_weight as i32,
        flush_filament_change_count: total_flush_filament_change_count,
        filament_change_count: total_filament_change_count,
    }
}
