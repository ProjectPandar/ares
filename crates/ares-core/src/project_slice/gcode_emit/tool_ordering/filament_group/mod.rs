//! Static ToolOrdering → FilamentGroup → Print::update_filament_maps_to_config.
mod context;
pub(in crate::project_slice::gcode_emit) mod dynamic;
mod enumeration;
mod flow;
mod kmedoids;
mod sequence;
mod sequential;
pub(super) use dynamic::update_dynamic_options;
pub(super) use sequential::plan as plan_sequential;

use super::super::{LayerTools, NozzleGroup, layered_group::LayeredNozzleGroupResult};
use crate::options::{
    FilamentVariantUse, project_config_views::ProjectConfigViews,
    refresh_dynamic_filament_variants, refresh_filament_map,
};
use crate::project::effective_config::types::ManualNozzleMaps;
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{AmsTray, OrcaInt, OrcaInts, ProjectFilamentMapMode, ProjectSettings, SliceError};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FilamentUsageType {
    SupportOnly,
    ModelOnly,
    Hybrid,
}

pub(super) struct Input<'a> {
    pub(super) settings: &'a ProjectSettings,
    pub(super) raw: &'a ProjectSettingsRaw,
    pub(super) plate_index: u32,
    pub(super) is_bbl: bool,
    pub(super) filaments_by_head: &'a [&'a [AmsTray]],
    pub(super) usage_types: &'a [FilamentUsageType],
}

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct DynamicOrder {
    pub(in crate::project_slice::gcode_emit) sequences: Vec<Vec<usize>>,
    pub(in crate::project_slice::gcode_emit) layered: LayeredNozzleGroupResult,
}

pub(super) struct Applied {
    pub(super) views: ProjectConfigViews,
    pub(super) groups: Vec<NozzleGroup>,
    pub(super) dynamic: Option<DynamicOrder>,
    pub(super) published_maps: Option<ManualNozzleMaps>,
}

pub(super) fn check_scope(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    used: &[usize],
    objects: usize,
    (is_bbl, multiple_nozzles): (bool, bool),
) -> Result<bool, SliceError> {
    let nozzle_diameters = settings.project.print.nozzle_diameter.0.len();
    // ToolOrdering.cpp:1799–1805 returns the fixed head map before grouping;
    // with dynamic reorder enabled (Print.cpp:5057–5072) it still runs per-range
    // ordering. Refuse heads > 2 where Native's refine_groups_by_Nozzle_State
    // reads unprintable_filaments[ext_id] past its size-2 vector
    // (FilamentGroupUtils.cpp:197, ToolOrdering.cpp:1982).
    if !is_bbl && nozzle_diameters > 1 {
        if !dynamic::is_dynamic_requested(settings, raw, used)? {
            return Ok(false);
        }
        return if nozzle_diameters == 2 {
            Ok(true)
        } else {
            Err(context::unsupported())
        };
    }
    let single_extruder = nozzle_diameters == 1;
    let mode = settings.project.gcode.filament_map_mode;
    let manual = mode == ProjectFilamentMapMode::Manual;
    // ToolOrdering.cpp:1824–1841 sends TPU through the multi-nozzle dispatch when
    // multiple nozzles are configured; the TPU split requires no multiple nozzles.
    let tpu_outside_flush_solver = uses_tpu(settings, used)
        && !(multiple_nozzles
            && (manual
                || mode == ProjectFilamentMapMode::AutoForFlush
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
        .any(|&id| crate::options::vector_at::str_def(filament_types, id, "filament_type") == "TPU")
}

pub(super) fn apply(
    checkpoint: &mut ProjectSettings,
    input: Input<'_>,
    (layers, geometry, config, planned, sequential_multi_object): (
        &[LayerTools],
        Vec<BTreeSet<usize>>,
        DynamicPrintConfig,
        Option<DynamicOrder>,
        bool,
    ),
) -> Result<Applied, SliceError> {
    apply_with(
        checkpoint,
        input,
        (layers, geometry),
        (config, planned),
        sequential_multi_object,
    )
}

fn apply_with(
    checkpoint: &mut ProjectSettings,
    input: Input<'_>,
    (layers, geometry): (&[LayerTools], Vec<BTreeSet<usize>>),
    (config, planned): (DynamicPrintConfig, Option<DynamicOrder>),
    sequential_multi_object: bool,
) -> Result<Applied, SliceError> {
    let current = input.settings;
    let context = context::Context::build_filament_group_context(
        &input,
        checkpoint,
        layers,
        geometry.clone(),
        (config.clone(), BTreeMap::new()),
    )?;
    let dynamic_order = if let Some(order) = planned {
        Some(order)
    } else if context.dynamic {
        Some(
            dynamic::plan(
                &context,
                (&input, checkpoint, &config),
                (layers, &geometry),
                false,
                &dynamic::NozzleStatusRecorder::new(),
            )?
            .0,
        )
    } else {
        None
    };
    let mut result = if let Some(order) = &dynamic_order {
        order
            .layered
            .default_map()
            .iter()
            .map(|&nozzle| usize::try_from(nozzle).unwrap_or(usize::MAX))
            .collect()
    } else if context.manual_multi_nozzle {
        enumeration::solve_manual(&context)?
    } else if context.auto_multi_nozzle || context.physical_nozzle_groups {
        enumeration::solve_multi_nozzle(&context)
    } else {
        enumeration::solve(&context)
    };
    if dynamic_order.is_some() {
        // Dynamic grouping has already produced the audited map; no static
        // manual or master-preference post-pass applies.
    } else if context.manual_multi_nozzle {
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
    let dynamic_support = dynamic_order
        .as_ref()
        .is_some_and(|order| order.layered.is_dynamic());
    let manual_mode = !matches!(
        input.settings.project.gcode.filament_map_mode,
        ProjectFilamentMapMode::AutoForFlush | ProjectFilamentMapMode::AutoForMatch
    );
    // Print.cpp:3721-3741 keeps by-object multi-object manual maps in the
    // config unchanged; the published grouping result stays separate.
    let skip_writeback = sequential_multi_object && manual_mode;
    // Print.cpp:3715-3716 publishes the grouping result in every static mode;
    // only the config write-back is gated by map_mode.
    let published_maps = Some(ManualNozzleMaps {
        extruders: heads.clone(),
        volumes: volumes.clone(),
        nozzles: nozzles.clone(),
    });
    if dynamic_support {
        for id in 0..context.total {
            heads.0[id] = result
                .get(id)
                .and_then(|&nozzle| result_groups.get(nozzle))
                .map_or(OrcaInt(0), |nozzle| OrcaInt(nozzle.extruder as i32 + 1));
        }
        // Print.cpp:4834-4852: the dynamic-support branch publishes only the
        // coarse extruder map directly; `filament_map_2` and the nozzle/volume
        // maps stay at their apply-time values.
        checkpoint.project.gcode.filament_map.clone_from(&heads);
        refreshed.project.gcode.filament_map.clone_from(&heads);
    } else if !skip_writeback
        && (current.project.gcode.filament_map != heads
            || current.project.gcode.filament_volume_map != volumes
            || current.project.gcode.filament_nozzle_map != nozzles)
    {
        for config in [&mut checkpoint.project.gcode, &mut refreshed.project.gcode] {
            config.filament_map.clone_from(&heads);
            config.filament_volume_map.clone_from(&volumes);
            config.filament_nozzle_map.clone_from(&nozzles);
        }
    }
    let mut views = if let Some(uses) = dynamic_support
        .then(|| {
            collect_filament_variant_uses(&dynamic_order.as_ref().unwrap().layered, checkpoint)
        })
        .flatten()
    {
        refresh_dynamic_filament_variants(checkpoint, &refreshed, input.raw, &uses)?
    } else {
        refresh_filament_map(
            checkpoint,
            &refreshed.project.gcode.filament_map,
            &refreshed,
            input.raw,
        )?
    };
    if dynamic_support {
        views.applied_filament_map = Some(current.project.gcode.filament_map.clone());
    }
    // Config export reads the refreshed full view. Preserve the applied volume
    // vector when the source project supplied a short nullable vector.
    if !dynamic_support && !skip_writeback {
        views.full.project.gcode.filament_volume_map = volumes.clone();
    }
    if context.manual_multi_nozzle && !dynamic_support && !skip_writeback {
        views.full.project.gcode.filament_nozzle_map = nozzles.clone();
        views.runtime.project.gcode.filament_nozzle_map = nozzles.clone();
        views.runtime_gcode.filament_nozzle_map = nozzles;
    }
    Ok(Applied {
        views,
        groups: result_groups,
        dynamic: dynamic_order,
        published_maps,
    })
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
    Err(SliceError::slicing(
        settings,
        plate_index,
        "Group error in manual mode. Please check nozzle count or regroup.",
        super::super::export_started(settings),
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
    // ToolOrdering.cpp:1803-1812: keep a support-only filament on Bowden.
    let holds_preferred_support = |head: usize| {
        context.prefer_non_model.get(head) == Some(&true)
            && context.used.iter().any(|&id| {
                context.nozzle_groups[result[id]].extruder == head
                    && context.usage_types.get(id) == Some(&FilamentUsageType::SupportOnly)
            })
    };
    if occupancy[other] > occupancy[master]
        && !holds_preferred_support(master)
        && !holds_preferred_support(other)
        && printable_swap
        && capacity_swap
    {
        let mut next = [0; 2];
        for &id in &context.used {
            let head = 1 - context.nozzle_groups[result[id]].extruder;
            let groups = &nozzles[head];
            result[id] = groups[next[head] % groups.len()];
            next[head] += 1;
        }
    }
}

/// `Print::collect_filament_variant_uses` (`Print.cpp:4761-4801`).
fn collect_filament_variant_uses(
    group: &LayeredNozzleGroupResult,
    checkpoint: &ProjectSettings,
) -> Option<Vec<Vec<FilamentVariantUse>>> {
    let filament_count = checkpoint.filament.gcode.filament_type.0.len();
    let extruder_types = &checkpoint.printer.gcode.extruder_type.0;
    if filament_count == 0 || extruder_types.is_empty() {
        return None;
    }
    let add_use = |set: &mut BTreeSet<FilamentVariantUse>, nozzle: &NozzleGroup| {
        if let Some(&extruder_type) = extruder_types.get(nozzle.extruder) {
            set.insert(FilamentVariantUse {
                extruder_type,
                volume: nozzle.volume,
                extruder_id: nozzle.extruder,
            });
        }
    };
    Some(
        (0..filament_count)
            .map(|filament| {
                let mut set = BTreeSet::new();
                for nozzle in group.nozzles_for_filament(filament) {
                    add_use(&mut set, nozzle);
                }
                if set.is_empty()
                    && let Some(nozzle) = group.nozzle_for_filament(filament, -1)
                {
                    add_use(&mut set, nozzle);
                }
                set.into_iter().collect()
            })
            .collect(),
    )
}

fn sized_seed(seed: &OrcaInts, count: usize, default: i32) -> OrcaInts {
    if seed.0.len() == count {
        seed.clone()
    } else {
        OrcaInts(vec![OrcaInt(default); count])
    }
}
