//! Static ToolOrdering → FilamentGroup → Print::update_filament_maps_to_config.
mod context;
mod enumeration;
mod flow;
mod kmedoids;
mod sequence;

use super::super::{LayerTools, NozzleGroup, print_sequence};
use crate::options::{project_config_views::ProjectConfigViews, refresh_filament_map};
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{AmsTray, OrcaInt, OrcaInts, ProjectFilamentMapMode, ProjectSettings, SliceError};
use std::collections::BTreeSet;

pub(super) struct Input<'a> {
    pub(super) settings: &'a ProjectSettings,
    pub(super) raw: &'a ProjectSettingsRaw,
    pub(super) plate_index: u32,
    pub(super) is_bbl: bool,
    pub(super) filaments_by_head: &'a [&'a [AmsTray]],
}

pub(super) fn check_scope(
    settings: &ProjectSettings,
    is_bbl: bool,
    used: &[usize],
    objects: usize,
    multiple_nozzles: bool,
) -> Result<bool, SliceError> {
    let nozzle_diameters = settings.project.print.nozzle_diameter.0.len();
    // ToolOrdering.cpp:1799–1805 returns the trivial map before grouping.
    if !is_bbl && nozzle_diameters > 1 {
        return Ok(false);
    }
    let single_extruder = nozzle_diameters == 1;
    let mode = settings.project.gcode.filament_map_mode;
    let manual = mode == ProjectFilamentMapMode::Manual;
    // ToolOrdering.cpp:1824–1841 sends TPU through the multi-nozzle dispatch when
    // multiple nozzles are configured; the TPU split requires no multiple nozzles.
    let tpu_outside_flush_solver = uses_tpu(settings, used)
        && !(multiple_nozzles
            && (mode == ProjectFilamentMapMode::AutoForFlush
                || mode == ProjectFilamentMapMode::AutoForMatch
                || single_extruder));
    if multiple_nozzles
        && !manual
        && (!matches!(nozzle_diameters, 1 | 2) || tpu_outside_flush_solver)
    {
        return Err(context::unsupported());
    }
    let automatic = (is_bbl || multiple_nozzles)
        && (nozzle_diameters > 1 || multiple_nozzles)
        && (!manual || multiple_nozzles)
        && !tpu_outside_flush_solver;
    let sequential = settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject;
    // Print.cpp:3670–3743 runs the static no-rack and multi-nozzle Match
    // solvers, plus the multi-nozzle Manual solver, on collected sequential layers.
    let sequential_mode_supported = matches!(
        mode,
        ProjectFilamentMapMode::AutoForFlush | ProjectFilamentMapMode::AutoForMatch
    ) || (mode == ProjectFilamentMapMode::Manual
        && multiple_nozzles);
    if automatic
        && ((sequential && objects > 1 && !sequential_mode_supported)
            || !matches!(nozzle_diameters, 1 | 2))
    {
        return Err(context::unsupported());
    }
    Ok(automatic)
}

fn uses_tpu(settings: &ProjectSettings, used: &[usize]) -> bool {
    let filament_types = &settings.filament.gcode.filament_type.0;
    used.iter()
        .any(|&id| filament_types.get(id).unwrap_or(&filament_types[0]) == "TPU")
}

pub(super) fn apply(
    checkpoint: &mut ProjectSettings,
    input: Input<'_>,
    layers: &[LayerTools],
    geometry: Vec<BTreeSet<usize>>,
    config: DynamicPrintConfig,
) -> Result<(ProjectConfigViews, Vec<NozzleGroup>), SliceError> {
    let current = input.settings;
    let context = context::Context::build_filament_group_context(
        &input, checkpoint, layers, geometry, config,
    )?;
    let mut result = if context.manual_multi_nozzle {
        enumeration::solve_manual(&context)?
    } else if context.auto_multi_nozzle || context.physical_nozzle_groups {
        enumeration::solve_multi_nozzle(&context)
    } else {
        enumeration::solve(&context)
    };
    if context.manual_multi_nozzle {
        check_manual_heads(&context, &result, current, input.plate_index)?;
    } else if current.project.gcode.filament_map_mode == ProjectFilamentMapMode::AutoForFlush {
        // ToolOrdering.cpp:1846–1855 applies master preference only in Flush mode.
        apply_master_extruder_preference(&context, &mut result);
    }
    // ToolOrdering.cpp:1859–1880,1901–1916: single-nozzle results index
    // the default list even when a physical head had no matching volume.
    let result_groups = if context.manual_multi_nozzle || context.auto_multi_nozzle {
        context.nozzle_groups
    } else {
        super::super::nozzle_group::static_groups(current)
    };
    let mut refreshed = current.clone();
    let mut heads = sized_seed(&current.project.gcode.filament_map, context.total, 1);
    let mut volumes = sized_seed(&current.project.gcode.filament_volume_map, context.total, 0);
    for &id in &context.used {
        if let Some(nozzle) = result_groups.get(result[id]) {
            heads.0[id] = OrcaInt(nozzle.extruder as i32 + 1);
            volumes.0[id] = OrcaInt(nozzle.volume);
        } else {
            heads.0[id] = OrcaInt(0);
            volumes.0[id] = OrcaInt(-1);
        }
    }
    let nozzles = OrcaInts(
        result
            .iter()
            .map(|&nozzle| {
                OrcaInt(
                    result_groups
                        .get(nozzle)
                        .map_or(-1, |group| group.group_id as i32),
                )
            })
            .collect(),
    );
    if current.project.gcode.filament_map != heads
        || current.project.gcode.filament_volume_map != volumes
        || current.project.gcode.filament_nozzle_map != nozzles
    {
        for config in [&mut checkpoint.project.gcode, &mut refreshed.project.gcode] {
            config.filament_map.clone_from(&heads);
            config.filament_volume_map.clone_from(&volumes);
            config.filament_nozzle_map.clone_from(&nozzles);
        }
    }
    let mut views = refresh_filament_map(
        checkpoint,
        &refreshed.project.gcode.filament_map,
        &refreshed,
        input.raw,
    )?;
    // Config export reads the refreshed full view. Preserve the applied volume
    // vector when the source project supplied a short nullable vector.
    views.full.project.gcode.filament_volume_map = volumes.clone();
    if context.manual_multi_nozzle {
        views.full.project.gcode.filament_nozzle_map = nozzles.clone();
        views.runtime.project.gcode.filament_nozzle_map = nozzles.clone();
        views.runtime_gcode.filament_nozzle_map = nozzles;
    }
    Ok((views, result_groups))
}

// ToolOrdering.cpp:1858–1873 checks the solver result against the Manual
// assignment. The slicing-error family preserves OrcaSlicer.cpp:6286–6291.
fn check_manual_heads(
    context: &context::Context,
    result: &[usize],
    settings: &ProjectSettings,
    plate_index: u32,
) -> Result<(), SliceError> {
    if context.used.iter().all(|&id| {
        context
            .nozzle_groups
            .get(result[id])
            .is_some_and(|nozzle| nozzle.extruder == context.manual_extruders[id])
    }) {
        return Ok(());
    }
    Err(print_sequence::slicing_failure(
        settings,
        plate_index,
        "Group error in manual mode. Please check nozzle count or regroup.",
    ))
}

// ToolOrdering.cpp:1682–1745,1842–1856: without loaded filaments, the
// master-preferred candidate wins the tie against the original grouping.
fn apply_master_extruder_preference(context: &context::Context, result: &mut [usize]) {
    let mut nozzles = [Vec::new(), Vec::new()];
    for nozzle in &context.nozzle_groups {
        nozzles[nozzle.extruder].push(nozzle.group_id);
    }
    if nozzles.iter().any(Vec::is_empty) {
        return;
    }
    let mut occupancy = [0; 2];
    for &id in &context.used {
        occupancy[context.nozzle_groups[result[id]].extruder] += 1;
    }
    let Some(master) = context.master.filter(|&master| master < 2) else {
        return;
    };
    let other = 1 - master;
    let printable_swap = context.used.iter().all(|&id| {
        let head = context.nozzle_groups[result[id]].extruder;
        !context.limits[1 - head].contains(&id)
    });
    let size_ok = |counts: [usize; 2]| (0..2).all(|head| counts[head] <= context.capacity[head]);
    let capacity_swap = !size_ok(occupancy) || size_ok([occupancy[1], occupancy[0]]);
    if occupancy[other] > occupancy[master] && printable_swap && capacity_swap {
        let mut next = [0; 2];
        for &id in &context.used {
            let head = 1 - context.nozzle_groups[result[id]].extruder;
            let groups = &nozzles[head];
            result[id] = groups[next[head] % groups.len()];
            next[head] += 1;
        }
    }
}

fn sized_seed(seed: &OrcaInts, count: usize, default: i32) -> OrcaInts {
    if seed.0.len() == count {
        seed.clone()
    } else {
        OrcaInts(vec![OrcaInt(default); count])
    }
}
