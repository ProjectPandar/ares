//! ToolOrdering.cpp:1477–1672,1750–1853: static physical-nozzle grouping context.
use super::super::super::{LayerTools, print_sequence};
use super::{FilamentUsageType, Input};
use crate::options::flush_matrix::FlushTable;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{
    ExtruderType, ProcessPrintSequence, ProjectFilamentMapMode, ProjectPrimeVolumeMode,
    ProjectSettings, SliceError,
};
use std::collections::{BTreeMap, BTreeSet};

mod inventory;
mod limits;
mod raw_options;
use inventory::Inventory;
use limits::{declaration_limits, expand_mixed_geometric_limits, remove_intersection};
pub(super) use raw_options::apply_raw_options;

use crate::project_slice::gcode_emit::tool_ordering::NozzleGroup;

pub(crate) struct Context {
    pub total: usize,
    pub used: Vec<usize>,
    pub layers: Vec<Vec<usize>>,
    pub matrices: Vec<Vec<Vec<f32>>>,
    pub limits: [BTreeSet<usize>; 2],
    pub volume_limits: Vec<BTreeSet<i32>>,
    pub volumes: [i32; 2],
    pub capacity: [usize; 2],
    pub master: Option<usize>,
    pub nozzle_status: BTreeMap<i32, i32>,
    pub custom: BTreeMap<usize, Vec<usize>>,
    pub load: [f32; 2],
    pub unload: [f32; 2],
    pub nozzle_groups: Vec<NozzleGroup>,
    pub manual_extruders: Vec<usize>,
    pub requested_volumes: Vec<i32>,
    pub manual_multi_nozzle: bool,
    pub auto_multi_nozzle: bool,
    pub physical_nozzle_groups: bool,
    pub use_kmedoids: bool,
    pub dynamic: bool,
    pub usage_types: Vec<FilamentUsageType>,
    pub prefer_non_model: Vec<bool>,
}

impl Context {
    pub(super) fn master_seed(&self) -> usize {
        self.master.unwrap_or(0)
    }

    pub(super) fn build_filament_group_context(
        input: &Input<'_>,
        checkpoint: &ProjectSettings,
        layers: &[LayerTools],
        geometric: Vec<BTreeSet<usize>>,
        (mut config, nozzle_status): (DynamicPrintConfig, BTreeMap<i32, i32>),
    ) -> Result<Self, SliceError> {
        let settings = input.settings;
        let total = settings.filament.gcode.filament_colour.0.len();
        let print = &settings.project.print;
        let heads = print.nozzle_diameter.0.len();
        // `get_flush_volumes_matrix` (`PrintConfig.hpp:2690-2699`) gives each head an empty
        // block and the original reads past it. The export only refuses longer palettes
        // (`GCode.cpp:8294-8297`).
        if total == 1 && print.flush_volumes_matrix.0.len() < heads {
            return Err(SliceError::slicing(
                settings,
                input.plate_index,
                "Flush volumes matrix do not match to the correct size!",
                super::super::super::export_started(settings),
            ));
        }
        apply_raw_options(input.raw, &mut config)?;
        let maxima = config
            .option("extruder_max_nozzle_count")
            .ints()
            .iter()
            .map(|count| usize::try_from(*count).expect("validated nozzle count"))
            .collect::<Vec<_>>();
        // ToolOrdering.cpp:1763–1764 selects the path before resolving inventory.
        let multiple_nozzles = maxima.iter().any(|count| *count > 1);
        let mode = settings.project.gcode.filament_map_mode;
        let manual_multi_nozzle = multiple_nozzles && mode == ProjectFilamentMapMode::Manual;
        let auto_multi_nozzle = multiple_nozzles && !manual_multi_nozzle;
        let mixed = config.option("filament_is_mixed");
        let has_filament_switcher = config.option("has_filament_switcher").bool();
        let mut used = layers
            .iter()
            .flat_map(|l| l.extruders.iter().copied())
            .collect::<Vec<_>>();
        used.sort_unstable();
        used.dedup();
        if (!multiple_nozzles && maxima.iter().any(|&count| count != 1))
            || !(heads == 2 || (heads == 1 && multiple_nozzles))
        {
            return Err(unsupported());
        }
        let rejected_mixed_slots = rejects_mixed_slots(settings, mixed.bools(), layers);
        // Print.cpp:5057–5072: the selector is active only for Auto For Flush
        // on a multi-head machine without mixed slots.
        let dynamic = config.option("enable_filament_dynamic_map").bool()
            && mode == ProjectFilamentMapMode::AutoForFlush
            && heads > 1
            && !used.iter().any(|&id| mixed.bools().get(id) == Some(&true));
        if multiple_nozzles
            && mode == ProjectFilamentMapMode::AutoForMatch
            && (input.is_bbl || heads == 1)
        {
            // FilamentGroup.cpp:1112–1127 flattens the usable per-head records.
            let mut machine_filament_list = input.filaments_by_head.iter().copied().flatten();
            if machine_filament_list.next().is_none() {
                return Err(SliceError::slicing(
                    settings,
                    input.plate_index,
                    "Empty ams filament in For-Match mode.",
                    super::super::super::export_started(settings),
                ));
            }
        }
        if rejected_mixed_slots {
            return Err(unsupported());
        }
        // ToolOrdering.cpp:1828–1841,1846–1855: a no-rack Match request
        // enters before the multi-nozzle empty-AMS branch and keeps the
        // automatic fallback without the outer master preference.
        let supported = manual_multi_nozzle
            || mode == ProjectFilamentMapMode::AutoForFlush
            || (mode == ProjectFilamentMapMode::AutoForMatch && !multiple_nozzles);
        if !supported {
            return Err(unsupported());
        }
        let nominal_volumes = std::array::from_fn(|head| {
            settings
                .project
                .gcode
                .nozzle_volume_type
                .0
                .get(head)
                .copied()
                .unwrap_or_default()
        });
        let inventory = Inventory::resolve(&config, nominal_volumes, &maxima, heads);
        let volumes = nominal_volumes.map(|volume| volume as i32);
        let manual_extruders = if manual_multi_nozzle {
            settings
                .project
                .gcode
                .filament_map
                .0
                .iter()
                .map(|id| (id.0 - 1) as usize)
                .collect()
        } else {
            Vec::new()
        };
        let requested_volumes = settings
            .project
            .gcode
            .filament_volume_map
            .0
            .iter()
            .map(|volume| volume.0)
            .collect();
        let nozzle_groups = inventory.expand(&print.nozzle_diameter);
        if nozzle_groups.is_empty() {
            // ToolOrdering.cpp:1640–1644 throws immediately after build_nozzle_list.
            return Err(SliceError::slicing(
                settings,
                input.plate_index,
                "No valid nozzle found. Please check nozzle count.",
                super::super::super::export_started(settings),
            ));
        }
        let default_groups =
            crate::project_slice::gcode_emit::tool_ordering::nozzle_group::static_groups(settings);
        let physical_nozzle_groups = !multiple_nozzles
            && matches!(
                mode,
                ProjectFilamentMapMode::AutoForFlush | ProjectFilamentMapMode::AutoForMatch
            )
            && !same_nozzle_groups(&nozzle_groups, &default_groups);
        let use_kmedoids =
            super::enumeration::use_kmedoids(&nozzle_groups, used.len(), &nozzle_status);
        let matrices = prepare_flush_matrices(settings, total, heads);
        let mut physical: [BTreeSet<usize>; 2] = Default::default();
        for &id in &used {
            let mask = settings
                .filament
                .gcode
                .filament_printable
                .0
                .get(id)
                .unwrap_or(&settings.filament.gcode.filament_printable.0[0])
                .0;
            if let Some(head) = (0..heads).find(|head| mask >> head & 1 == 0) {
                physical[head].insert(id);
            }
        }
        let mut geometric_heads: [BTreeSet<usize>; 2] = Default::default();
        for (head, rows) in geometric.into_iter().enumerate() {
            geometric_heads[head] = rows;
        }
        if mixed.bools().contains(&true) {
            expand_mixed_geometric_limits(&mut geometric_heads, mixed.bools(), input.raw);
        }
        remove_intersection(&mut physical);
        remove_intersection(&mut geometric_heads);
        // collect_unprintable_limits keeps the first owner on cross-source conflicts.
        let mut limits: [BTreeSet<usize>; 2] = std::array::from_fn(|head| {
            physical[head]
                .union(&geometric_heads[head])
                .copied()
                .filter(|id| !physical[1 - head].contains(id))
                .collect()
        });
        let volume_limits = declaration_limits(settings, checkpoint, &used, total);
        if !auto_multi_nozzle {
            for nozzle in &nozzle_groups {
                limits[nozzle.extruder].extend(
                    used.iter()
                        .copied()
                        .filter(|id| volume_limits[*id].contains(&nozzle.volume)),
                );
            }
        }
        remove_intersection(&mut limits);
        let mut capacity = [0; 2];
        for (head, wire) in settings
            .project
            .gcode
            .extruder_ams_count
            .0
            .iter()
            .enumerate()
            .take(2)
        {
            for entry in wire.split('|') {
                let (size, count) = entry.split_once('#').expect("validated AMS count");
                capacity[head] += size.parse::<usize>().expect("validated AMS size")
                    * count.parse::<usize>().expect("validated AMS quantity");
            }
        }
        for value in &mut capacity {
            *value = (*value).max(1);
        }
        if has_filament_switcher {
            for value in &mut capacity {
                *value = (*value).max(total);
            }
        }
        let custom = custom_sequences(settings, layers)?;
        let usage_types = (0..total)
            .map(|index| {
                input
                    .usage_types
                    .get(index)
                    .copied()
                    .unwrap_or(FilamentUsageType::ModelOnly)
            })
            .collect();
        let prefer_non_model = (0..heads)
            .map(|head| {
                settings.printer.gcode.extruder_type.0.get(head) == Some(&ExtruderType::Bowden)
            })
            .collect();
        Ok(Self {
            total,
            used,
            layers: layers.iter().map(|l| l.extruders.clone()).collect(),
            matrices,
            limits,
            volume_limits,
            volumes,
            capacity,
            master: settings
                .printer
                .gcode
                .master_extruder_id
                .0
                .checked_sub(1)
                .and_then(|id| usize::try_from(id).ok())
                .filter(|&id| id < heads),
            nozzle_status,
            custom,
            load: [
                settings.printer.gcode.machine_load_filament_time.0 as f32,
                (settings.printer.gcode.machine_load_filament_time.0 / 2.0) as f32,
            ],
            unload: [
                settings.printer.gcode.machine_unload_filament_time.0 as f32,
                (settings.printer.gcode.machine_unload_filament_time.0 / 2.0) as f32,
            ],
            nozzle_groups,
            manual_extruders,
            requested_volumes,
            manual_multi_nozzle,
            auto_multi_nozzle,
            physical_nozzle_groups,
            use_kmedoids,
            dynamic,
            usage_types,
            prefer_non_model,
        })
    }
}

fn same_nozzle_groups(left: &[NozzleGroup], right: &[NozzleGroup]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left.extruder == right.extruder
                && left.group_id == right.group_id
                && left.diameter == right.diameter
                && left.volume == right.volume
        })
}

fn prepare_flush_matrices(
    settings: &ProjectSettings,
    total: usize,
    heads: usize,
) -> Vec<Vec<Vec<f32>>> {
    let print = &settings.project.print;
    let multipliers = if print.prime_volume_mode == ProjectPrimeVolumeMode::Fast {
        &print.flush_multiplier_fast.0
    } else {
        &print.flush_multiplier.0
    };
    let values = &print.flush_volumes_matrix.0;
    (0..heads)
        .map(|head| {
            let multiplier = multipliers.get(head).map_or(1.0, |v| v.0);
            let table = FlushTable::head(values, heads, head, total);
            (0..total)
                .map(|row| {
                    (0..total)
                        .map(|col| {
                            let raw = table.cell(row, col) as f32;
                            (f64::from(raw) * multiplier) as f32
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
}

fn custom_sequences(
    settings: &ProjectSettings,
    layers: &[LayerTools],
) -> Result<BTreeMap<usize, Vec<usize>>, SliceError> {
    let print = &settings.project.print;
    let rows = print_sequence::rows(
        print.other_layers_print_sequence_nums.0,
        &print.other_layers_print_sequence.0,
    );
    let mut custom = BTreeMap::new();
    for (index, layer) in layers.iter().enumerate() {
        let layer_number = index as i32 + 1;
        if let Some(row) = rows
            .iter()
            .copied()
            .rev()
            .find(|row| layer_number >= row[0].0 && layer_number <= row[1].0)
        {
            let sequence = row[2..]
                .iter()
                .map(|v| (v.0 as u32).wrapping_sub(1) as usize)
                .filter(|id| layer.extruders.contains(id))
                .collect::<Vec<_>>();
            if !sequence.is_empty() {
                custom.insert(index, sequence);
            }
        }
    }
    Ok(custom)
}

fn rejects_mixed_slots(settings: &ProjectSettings, flags: &[bool], layers: &[LayerTools]) -> bool {
    if !flags.contains(&true) {
        return false;
    }
    let print = &settings.process.print;
    if settings.project.gcode.filament_map_mode != ProjectFilamentMapMode::AutoForFlush
        || !matches!(
            print.print_sequence,
            ProcessPrintSequence::ByLayer | ProcessPrintSequence::ByObject
        )
    {
        return true;
    }
    // ToolOrdering.cpp:2903–2908 groups the physical tools after mixed resolution.
    layers.iter().any(|layer| {
        layer
            .extruders
            .iter()
            .any(|&id| flags.get(id) == Some(&true))
    })
}

pub(super) fn unsupported() -> SliceError {
    SliceError::InvalidInput("unsupported automatic filament grouping context".to_owned())
}
