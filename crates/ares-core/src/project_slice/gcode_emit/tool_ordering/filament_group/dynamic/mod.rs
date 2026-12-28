//! `ToolOrdering.cpp:2080–2255`: per-combo-range dynamic filament planning.

mod refine;
mod reorder;
mod status;
pub(in crate::project_slice::gcode_emit) use status::NozzleStatusRecorder;

use std::collections::{BTreeMap, BTreeSet};

use super::super::super::LayerTools;
use super::super::super::print_sequence;
use super::super::super::reorder::custom_sequences;
use super::{
    DynamicOrder, Input, apply_master_extruder_preference,
    context::{self, Context},
    enumeration,
};
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{ProjectFilamentMapMode, ProjectSettings, SliceError};

pub(in crate::project_slice::gcode_emit::tool_ordering::recommend) fn update_dynamic_options(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    mut config: DynamicPrintConfig,
    used: &[usize],
    used_mixed: &[usize],
) -> Result<(DynamicPrintConfig, bool), SliceError> {
    context::apply_raw_options(raw, &mut config)?;
    let mixed = config.option("filament_is_mixed");
    let enabled = config.option("enable_filament_dynamic_map").bool()
        && settings.project.gcode.filament_map_mode == ProjectFilamentMapMode::AutoForFlush
        && settings.project.print.nozzle_diameter.0.len() > 1
        && used_mixed.is_empty()
        && !used.iter().any(|&id| mixed.bools().get(id) == Some(&true));
    Ok((config, enabled))
}

pub(in crate::project_slice::gcode_emit::tool_ordering::recommend) fn is_dynamic_requested(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    used: &[usize],
) -> Result<bool, SliceError> {
    if raw.get("enable_filament_dynamic_map").is_none()
        || settings.project.gcode.filament_map_mode != ProjectFilamentMapMode::AutoForFlush
        || settings.project.print.nozzle_diameter.0.len() <= 1
    {
        return Ok(false);
    }
    let (_, enabled) =
        update_dynamic_options(settings, raw, DynamicPrintConfig::new(settings)?, used, &[])?;
    Ok(enabled)
}

#[derive(Clone, Default)]
struct PlanRes {
    map: Vec<i32>,
    order: Vec<usize>,
}

pub(super) fn plan(
    context: &Context,
    (input, checkpoint, config): (&Input<'_>, &ProjectSettings, &DynamicPrintConfig),
    (layers, geometric): (&[LayerTools], &[BTreeSet<usize>]),
    seeded: bool,
    initial_status: &NozzleStatusRecorder,
) -> Result<(DynamicOrder, NozzleStatusRecorder), SliceError> {
    let layer_fils = layers
        .iter()
        .map(|layer| layer.extruders.clone())
        .collect::<Vec<_>>();
    let mut tool_status = initial_status.clone();
    if layer_fils.is_empty() {
        return Ok((DynamicOrder::default(), tool_status));
    }
    let mut results = vec![PlanRes::default(); layer_fils.len()];
    let mut ranges = Vec::<(usize, usize, Vec<usize>)>::new();
    let mut index = 0;
    while index < layer_fils.len() {
        let mut combo = layer_fils[index].clone();
        combo.sort_unstable();
        combo.dedup();
        if combo.is_empty() {
            index += 1;
            continue;
        }
        let start = index;
        let mut end = index;
        while end + 1 < layer_fils.len() {
            let mut next = layer_fils[end + 1].clone();
            next.sort_unstable();
            next.dedup();
            if next != combo {
                break;
            }
            end += 1;
        }
        ranges.push((start, end, combo));
        index = end + 1;
    }
    let print = &input.settings.project.print;
    let custom_rows = print_sequence::rows(
        print.other_layers_print_sequence_nums.0,
        &print.other_layers_print_sequence.0,
    );
    let global_custom = custom_sequences(layers, input.settings, &custom_rows, false, seeded);
    let mut fil_nozzle_map = vec![-1_i32; context.total];
    let mut fil_first_nozzle = BTreeMap::<usize, i32>::new();
    let mut used_filaments = BTreeSet::new();
    for (start, end, combo) in ranges {
        let range_layers = &layers[start..=end];
        let range_context = Context::build_filament_group_context(
            input,
            checkpoint,
            range_layers,
            geometric.to_vec(),
            (config.clone(), tool_status.nozzle_filament_map().clone()),
        )?;
        used_filaments.extend(combo);
        let heads = input.settings.project.print.nozzle_diameter.0.len();
        let nozzle_map = if !input.is_bbl && heads > 1 {
            // ToolOrdering.cpp:1799-1805: non-BBL multi-extruder printers do not
            // group filaments; filament i maps to head i, extras to master.
            let master = input.settings.printer.gcode.master_extruder_id.0 - 1;
            let mut map = vec![master; range_context.total];
            for (id, slot) in map.iter_mut().enumerate().take(heads) {
                *slot = id as i32;
            }
            map
        } else if !range_context.manual_multi_nozzle && !range_context.auto_multi_nozzle {
            if let Some(tpu) = crate::options::filament_map_recommend::used_tpu_map(
                input.settings,
                &range_context.used,
                input.is_bbl,
            ) {
                tpu.0
                    .iter()
                    .map(|id| {
                        range_context
                            .nozzle_groups
                            .iter()
                            .position(|group| group.extruder as i32 == id.0 - 1)
                            .unwrap_or(0) as i32
                    })
                    .collect()
            } else {
                let mut map = if range_context.physical_nozzle_groups {
                    enumeration::solve_multi_nozzle(&range_context)
                } else {
                    enumeration::solve(&range_context)
                };
                if input.settings.project.gcode.filament_map_mode
                    == ProjectFilamentMapMode::AutoForFlush
                {
                    apply_master_extruder_preference(&range_context, &mut map);
                }
                map.iter()
                    .map(|&index| {
                        range_context
                            .nozzle_groups
                            .get(index)
                            .map_or(-1, |group| group.group_id as i32)
                    })
                    .collect()
            }
        } else {
            let mut map = if range_context.manual_multi_nozzle {
                enumeration::solve_manual(&range_context)?
            } else if range_context.auto_multi_nozzle || range_context.physical_nozzle_groups {
                enumeration::solve_multi_nozzle(&range_context)
            } else {
                enumeration::solve(&range_context)
            };
            if !range_context.manual_multi_nozzle
                && input.settings.project.gcode.filament_map_mode
                    == ProjectFilamentMapMode::AutoForFlush
            {
                apply_master_extruder_preference(&range_context, &mut map);
            }
            map.iter()
                .map(|&index| {
                    range_context
                        .nozzle_groups
                        .get(index)
                        .map_or(-1, |group| group.group_id as i32)
                })
                .collect()
        };
        let group_result = LayeredNozzleGroupResult::single(
            nozzle_map,
            &range_context.nozzle_groups,
            &range_context.used,
        )
        .unwrap_or_default();
        let refined = refine::refine(context, &group_result, tool_status.nozzle_filament_map());
        let mut local_custom = BTreeMap::new();
        for (&global, sequence) in &global_custom {
            if global >= start && global <= end {
                local_custom.insert(global - start, sequence.clone());
            }
        }
        let sequences = reorder::reorder_multi_nozzle(
            (&layer_fils[start], &layer_fils[start..=end]),
            &refined,
            context,
            &local_custom,
            &tool_status,
        );
        if let Some(last_seq) = sequences.last() {
            let nozzles = last_seq.iter().filter_map(|&fil_id| {
                refined
                    .nozzle_for_filament(fil_id, -1)
                    .map(|nozzle| (fil_id, nozzle))
            });
            for (fil_id, nozzle) in nozzles {
                fil_nozzle_map[fil_id] = nozzle.group_id as i32;
                fil_first_nozzle
                    .entry(fil_id)
                    .or_insert(nozzle.group_id as i32);
                tool_status.set_current_extruder_id(nozzle.extruder as i32);
                tool_status.set_nozzle_status(
                    nozzle.group_id as i32,
                    fil_id as i32,
                    nozzle.extruder as i32,
                );
            }
        }
        for (local_layer, sequence) in sequences.into_iter().enumerate() {
            let global_layer = start + local_layer;
            results[global_layer].map.clone_from(&fil_nozzle_map);
            results[global_layer].order = sequence;
        }
    }
    for result in &mut results {
        for (fil_id, slot) in result.map.iter_mut().enumerate() {
            if *slot != -1 {
                continue;
            }
            *slot = fil_first_nozzle
                .get(&fil_id)
                .copied()
                .filter(|_| used_filaments.contains(&fil_id))
                .unwrap_or(0);
        }
    }
    let layer_maps = results
        .iter()
        .map(|result| result.map.clone())
        .collect::<Vec<_>>();
    let sequences = results
        .iter()
        .map(|result| result.order.clone())
        .collect::<Vec<_>>();
    let layered = LayeredNozzleGroupResult::layered(
        layer_maps,
        &context.nozzle_groups,
        &context.used,
        sequences.clone(),
    )
    .unwrap_or_default();
    Ok((DynamicOrder { sequences, layered }, tool_status))
}
