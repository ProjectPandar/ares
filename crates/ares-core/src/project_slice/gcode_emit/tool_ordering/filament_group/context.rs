//! ToolOrdering.cpp:1477–1672,1750–1853: static physical-nozzle grouping context.
use super::super::super::LayerTools;
use super::{Input, slicing_failure};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, ProjectPrimeVolumeMode, ProjectSettings,
    SliceError,
};
use std::collections::{BTreeMap, BTreeSet};

mod inventory;
use inventory::Inventory;

use crate::project_slice::gcode_emit::tool_ordering::NozzleGroup;

pub(super) struct Context {
    pub total: usize,
    pub used: Vec<usize>,
    pub layers: Vec<Vec<usize>>,
    pub matrices: [Vec<Vec<f32>>; 2],
    pub limits: [BTreeSet<usize>; 2],
    pub volume_limits: Vec<BTreeSet<i32>>,
    pub volumes: [i32; 2],
    pub capacity: [usize; 2],
    pub master: usize,
    pub custom: BTreeMap<usize, Vec<usize>>,
    pub load: [f32; 2],
    pub unload: [f32; 2],
    pub nozzle_groups: Vec<NozzleGroup>,
    pub manual_extruders: Vec<usize>,
    pub requested_volumes: Vec<i32>,
    pub manual_multi_nozzle: bool,
    pub auto_multi_nozzle: bool,
}

impl Context {
    pub(super) fn build_filament_group_context(
        input: &Input<'_>,
        checkpoint: &ProjectSettings,
        layers: &[LayerTools],
        geometric: Vec<BTreeSet<usize>>,
        mut config: DynamicPrintConfig,
    ) -> Result<Self, SliceError> {
        let settings = input.settings;
        let total = settings.filament.gcode.filament_colour.0.len();
        let print = &settings.project.print;
        // prepare_flush_matrices partitions by physical head, not selected columns.
        if print.flush_volumes_matrix.0.len() != 2 * total * total {
            return Err(SliceError::InvalidInput(
                "Flush volumes matrix do not match to the correct size!".to_owned(),
            ));
        }
        let raw_tokens = input
            .raw
            .iter()
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(SliceError::InvalidInput)?;
        for key in [
            "enable_filament_dynamic_map",
            "has_filament_switcher",
            "filament_is_mixed",
            "extruder_max_nozzle_count",
            "extruder_nozzle_stats",
        ] {
            let default = crate::option_definition(key)
                .expect("registered grouping option")
                .default_wire_value;
            config.set_deserialize_strict(
                key,
                raw_tokens
                    .get(key)
                    .and_then(Option::as_deref)
                    .unwrap_or(default),
            )?;
        }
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
        if config.option("enable_filament_dynamic_map").bool()
            || config.option("has_filament_switcher").bool()
            || rejects_mixed_slots(settings, config.option("filament_is_mixed").bools(), layers)
            || (!multiple_nozzles && maxima.iter().any(|&count| count != 1))
            || print.nozzle_diameter.0.len() != 2
        {
            return Err(unsupported());
        }
        if input.is_bbl && multiple_nozzles && mode == ProjectFilamentMapMode::AutoForMatch {
            // FilamentGroup.cpp:1112–1127 flattens the usable per-head records.
            let mut machine_filament_list = input.filaments_by_head.iter().copied().flatten();
            if machine_filament_list.next().is_none() {
                return Err(slicing_failure(
                    settings,
                    input.plate_index,
                    "Empty ams filament in For-Match mode.",
                ));
            }
        }
        if !manual_multi_nozzle && mode != ProjectFilamentMapMode::AutoForFlush {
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
        let has_hybrid_head = nominal_volumes.contains(&crate::NozzleVolumeType::Hybrid);
        let inventory = Inventory::resolve(&config, nominal_volumes, &maxima, multiple_nozzles)?;
        let volumes = nominal_volumes.map(|volume| volume as i32);
        let mut used = layers
            .iter()
            .flat_map(|l| l.extruders.iter().copied())
            .collect::<Vec<_>>();
        used.sort_unstable();
        used.dedup();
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
        if auto_multi_nozzle {
            if !inventory.fits_small_enumeration(used.len()) {
                return Err(unsupported());
            }
        } else if used.len() >= 14 {
            return Err(unsupported());
        }
        let nozzle_groups = inventory.expand(&print.nozzle_diameter);
        let matrices = prepare_flush_matrices(settings, total);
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
            if let Some(head) = (0..2).find(|head| mask >> head & 1 == 0) {
                physical[head].insert(id);
            }
        }
        let mut geometric: [BTreeSet<usize>; 2] = geometric.try_into().unwrap();
        remove_intersection(&mut physical);
        remove_intersection(&mut geometric);
        // collect_unprintable_limits keeps the first owner on cross-source conflicts.
        let mut limits: [BTreeSet<usize>; 2] = std::array::from_fn(|head| {
            physical[head]
                .union(&geometric[head])
                .copied()
                .filter(|id| !physical[1 - head].contains(id))
                .collect()
        });
        let volume_limits = declaration_limits(settings, checkpoint, &used, total);
        if !auto_multi_nozzle {
            for head in 0..2 {
                limits[head].extend(
                    used.iter()
                        .copied()
                        .filter(|id| volume_limits[*id].contains(&volumes[head])),
                );
            }
        }
        remove_intersection(&mut limits);
        // Leave incompatible effective inventories outside the zero-count
        // and Hybrid parity slices; the bounded solver assumes a usable nozzle.
        if auto_multi_nozzle
            && (has_hybrid_head || inventory.has_empty_head())
            && (nozzle_groups.is_empty()
                || used.iter().any(|id| {
                    !nozzle_groups.iter().any(|nozzle| {
                        !limits[nozzle.extruder].contains(id)
                            && !volume_limits[*id].contains(&nozzle.volume)
                    })
                }))
        {
            return Err(unsupported());
        }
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
        let custom = custom_sequences(settings, layers);
        Ok(Self {
            total,
            used,
            layers: layers.iter().map(|l| l.extruders.clone()).collect(),
            matrices,
            limits,
            volume_limits,
            volumes,
            capacity,
            master: settings.printer.gcode.master_extruder_id.0 as usize - 1,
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
        })
    }
}

fn prepare_flush_matrices(settings: &ProjectSettings, total: usize) -> [Vec<Vec<f32>>; 2] {
    let print = &settings.project.print;
    let multipliers = if print.prime_volume_mode == ProjectPrimeVolumeMode::Fast {
        &print.flush_multiplier_fast.0
    } else {
        &print.flush_multiplier.0
    };
    std::array::from_fn(|head| {
        let multiplier = multipliers.get(head).map_or(1.0, |v| v.0);
        (0..total)
            .map(|row| {
                (0..total)
                    .map(|col| {
                        let raw = print.flush_volumes_matrix.0
                            [head * total * total + row * total + col]
                            as f32;
                        (f64::from(raw) * multiplier) as f32
                    })
                    .collect()
            })
            .collect()
    })
}

fn declaration_limits(
    settings: &ProjectSettings,
    checkpoint: &ProjectSettings,
    used: &[usize],
    total: usize,
) -> Vec<BTreeSet<i32>> {
    let declarations = &checkpoint.filament.gcode;
    let mut declared = BTreeMap::<usize, BTreeSet<i32>>::new();
    for (index, variant) in declarations.filament_extruder_variant.0.iter().enumerate() {
        if let Some(volume) = volume_type(variant) {
            let id = checkpoint
                .project
                .preset
                .filament_self_index
                .0
                .get(index)
                .map_or(1, |v| v.0) as usize
                - 1;
            declared.entry(id).or_default().insert(volume);
        }
    }
    let mut volume_limits = vec![BTreeSet::new(); total];
    for (id, allowed) in declared {
        if !used.contains(&id) {
            continue;
        }
        for volume in &settings.printer.gcode.printer_extruder_variant.0 {
            if let Some(volume) = volume_type(volume)
                && !allowed.contains(&volume)
            {
                volume_limits[id].insert(volume);
            }
        }
    }
    volume_limits
}

fn custom_sequences(
    settings: &ProjectSettings,
    layers: &[LayerTools],
) -> BTreeMap<usize, Vec<usize>> {
    let print = &settings.project.print;
    let mut custom = BTreeMap::new();
    let configured = &print.other_layers_print_sequence.0;
    let ranges = print.other_layers_print_sequence_nums.0 as usize;
    if let Some(width) = configured.len().checked_div(ranges) {
        for (index, layer) in layers.iter().enumerate() {
            let layer_number = index as i32 + 1;
            if let Some(row) = configured
                .chunks_exact(width)
                .rev()
                .find(|row| layer_number >= row[0].0 && layer_number <= row[1].0)
            {
                let sequence = row[2..]
                    .iter()
                    .map(|v| (v.0 as u32).wrapping_sub(1) as usize)
                    .filter(|id| layer.extruders.contains(id))
                    .collect::<Vec<_>>();
                assert_eq!(sequence.len(), layer.extruders.len());
                custom.insert(index, sequence);
            }
        }
    }
    custom
}

fn remove_intersection(sets: &mut [BTreeSet<usize>; 2]) {
    let common = sets[0].intersection(&sets[1]).copied().collect::<Vec<_>>();
    for id in common {
        sets[0].remove(&id);
        sets[1].remove(&id);
    }
}

// PrintConfig.cpp:912–935: strip an extruder-type prefix and parse the remaining volume.
fn volume_type(variant: &str) -> Option<i32> {
    ["Direct Drive", "Bowden"].into_iter().find_map(|prefix| {
        variant.find(prefix).and_then(|position| {
            let mut volume = variant.to_owned();
            volume.replace_range(position..position + prefix.len(), "");
            match volume.trim() {
                "Standard" => Some(0),
                "High Flow" => Some(1),
                "TPU High Flow" => Some(3),
                "E3D High Flow" => Some(5),
                "Extra High Flow" => Some(6),
                _ => None,
            }
        })
    })
}

fn rejects_mixed_slots(settings: &ProjectSettings, flags: &[bool], layers: &[LayerTools]) -> bool {
    if !flags.contains(&true) {
        return false;
    }
    if settings.project.gcode.filament_map_mode != ProjectFilamentMapMode::AutoForFlush
        || settings.process.print.print_sequence != ProcessPrintSequence::ByLayer
    {
        return true;
    }
    // ToolOrdering.cpp:2255–2271 records the logical slot before resolving it.
    layers.iter().any(|layer| {
        !layer.mixed_resolution.is_empty()
            || !layer.mixed_sublayers.is_empty()
            || layer
                .extruders
                .iter()
                .any(|&id| flags.get(id) == Some(&true))
    })
}

pub(super) fn unsupported() -> SliceError {
    SliceError::InvalidInput("unsupported automatic filament grouping context".to_owned())
}
