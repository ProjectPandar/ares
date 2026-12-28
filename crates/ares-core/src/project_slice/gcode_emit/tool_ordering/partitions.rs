//! `ToolOrdering.cpp:816–919`, including the raft separation-gap layer.

use super::LayerTools;
use crate::{ProcessTimelapseType, ProjectSettings};

const EPSILON: f64 = 1e-4;

pub(in crate::project_slice::gcode_emit) fn max_layer_height(
    settings: &ProjectSettings,
    max_object_layer_height: f64,
) -> f64 {
    // `ToolOrdering.cpp:137–149`; normalized option vectors duplicate their first value.
    let print = &settings.project.print;
    print
        .nozzle_diameter
        .0
        .iter()
        .enumerate()
        .map(|(index, nozzle)| {
            let height = print
                .max_layer_height
                .0
                .get(index)
                .unwrap_or(&print.max_layer_height.0[0])
                .0;
            if height == 0.0 {
                0.75 * nozzle.0
            } else {
                height
            }
        })
        .fold(f64::MAX, f64::min)
        .max(max_object_layer_height)
}

pub(super) fn fill(
    layers: &mut Vec<LayerTools>,
    settings: &ProjectSettings,
    object_bottom_z: f64,
    max_layer_height: f64,
) {
    if layers.is_empty() {
        return;
    }
    let mut last = None;
    for layer in layers.iter_mut() {
        layer.wipe_tower_partitions = layer.extruders.len();
        if let Some(&first) = layer.extruders.first() {
            layer.wipe_tower_partitions -= usize::from(last.is_none() || last == Some(first));
            last = layer.extruders.last().copied();
        }
    }
    let mut upper = 0;
    for layer in layers.iter_mut().rev() {
        upper = upper.max(layer.wipe_tower_partitions);
        layer.wipe_tower_partitions = upper;
    }
    let wrapping = settings.process.gcode.enable_wrapping_detection.0;
    for layer in layers
        .iter_mut()
        .take(settings.printer.gcode.wrapping_detection_layers.0 as usize)
    {
        layer.has_wipe_tower = wrapping;
    }
    let smooth = settings.process.print.timelapse_type == ProcessTimelapseType::Smooth;
    let belt = settings.printer.remaining.belt_printer.0;
    for layer in layers.iter_mut() {
        layer.has_wipe_tower |= ((layer.has_object || layer.has_support)
            && (smooth || layer.wipe_tower_partitions > 0))
            || (!belt && layer.print_z < object_bottom_z + EPSILON);
    }
    if !belt {
        raft_gap(layers, object_bottom_z, max_layer_height);
    }
    continuity(layers, max_layer_height);
    for i in 0..layers.len() - 1 {
        if layers[i].extruders.is_empty() || layers[i + 1].extruders.is_empty() {
            break;
        }
        if !layers[i + 1].has_wipe_tower
            && (layers[i + 1].extruders.first() != layers[i].extruders.last()
                || layers[i + 1].extruders.len() > 1)
        {
            layers[i + 1].has_wipe_tower = true;
        }
        let mut last_z = layers[i + 1].print_z;
        let mut j = i + 2;
        while j < layers.len() - 1 && !layers[j].has_wipe_tower {
            if layers[j + 1].print_z - last_z > max_layer_height + EPSILON {
                layers[j].has_wipe_tower = !wrapping;
                last_z = layers[j].print_z;
            }
            j += 1;
        }
    }
    // `ToolOrdering.cpp:1244-1275` (v2.5.5 135f383e): precise Z height
    // can leave layers closer than the minimum layer height; a tower layer
    // that thin joins the tower layer below and keeps its z and height.
    let min_tower_layer_height = calc_min_layer_height(settings).max(1e-3);
    let mut wipe_tower_print_z_last = 0.0;
    let mut tower_layer_end: Option<usize> = None;
    let mut tower_layer_changes = false;
    let mut current_extruder: Option<usize> = None;
    for index in 0..layers.len() {
        layers[index].wipe_tower_layer_ends = true;
        let changes = !layers[index].extruders.is_empty()
            && (current_extruder.is_none()
                || layers[index].extruders.len() > 1
                || layers[index].extruders.first().copied() != current_extruder);
        if let Some(&last) = layers[index].extruders.last() {
            current_extruder = Some(last);
        }
        if !layers[index].has_wipe_tower {
            continue;
        }
        if let Some(end) = tower_layer_end
            && !layers[index].extruders.is_empty()
            && layers[index].print_z - wipe_tower_print_z_last + EPSILON < min_tower_layer_height
        {
            let (end_print_z, end_height) = (
                layers[end].wipe_tower_print_z,
                layers[end].wipe_tower_layer_height,
            );
            layers[index].wipe_tower_print_z = end_print_z;
            layers[index].wipe_tower_layer_height = end_height;
            if changes || !tower_layer_changes {
                layers[end].wipe_tower_layer_ends = false;
                tower_layer_end = Some(index);
            } else {
                layers[index].wipe_tower_layer_ends = false;
            }
            tower_layer_changes |= changes;
        } else {
            layers[index].wipe_tower_print_z = layers[index].print_z;
            layers[index].wipe_tower_layer_height = layers[index].print_z - wipe_tower_print_z_last;
            wipe_tower_print_z_last = layers[index].print_z;
            tower_layer_end = Some(index);
            tower_layer_changes = changes;
        }
    }
}

fn calc_min_layer_height(settings: &ProjectSettings) -> f64 {
    let print = &settings.project.print;
    if print.nozzle_diameter.0.is_empty() {
        return 0.0;
    }
    let Some(first) = print.min_layer_height.0.first() else {
        return 0.0;
    };
    (0..print.nozzle_diameter.0.len())
        .map(|index| print.min_layer_height.0.get(index).unwrap_or(first).0)
        .fold(f64::MAX, f64::min)
}

fn continuity(layers: &mut Vec<LayerTools>, max_layer_height: f64) {
    // `ToolOrdering.cpp:1135-1211`: entries sandwiched between wipe-tower layers
    // are marked and seeded with a neighbouring extruder when empty, so a layer
    // that must run does not produce empty extruders; oversized gaps between
    // marked neighbours gain virtual layers at the midpoint, re-evaluating the
    // same index after each insertion.
    let Some(first) = layers.iter().position(|layer| layer.has_wipe_tower) else {
        return;
    };
    let last = layers
        .iter()
        .rposition(|layer| layer.has_wipe_tower)
        .expect("first marked layer exists");
    for index in first + 1..last {
        layers[index].has_wipe_tower = true;
        if layers[index].extruders.is_empty() {
            let seed = layers[..index]
                .iter()
                .rev()
                .find_map(|layer| layer.extruders.last().copied())
                .or_else(|| {
                    layers[index + 1..]
                        .iter()
                        .find_map(|layer| layer.extruders.first().copied())
                });
            if let Some(seed) = seed {
                layers[index].extruders.push(seed);
            }
        }
    }
    let mut index = 0;
    while index + 1 < layers.len() {
        let gap = layers[index + 1].print_z - layers[index].print_z;
        if !layers[index].has_wipe_tower
            || !layers[index + 1].has_wipe_tower
            || gap <= max_layer_height + EPSILON
        {
            index += 1;
            continue;
        }
        let mut layer = LayerTools {
            print_z: 0.5 * (layers[index].print_z + layers[index + 1].print_z),
            has_wipe_tower: true,
            wipe_tower_partitions: layers[index + 1].wipe_tower_partitions,
            ..Default::default()
        };
        if let Some(&extruder) = layers[index + 1].extruders.first() {
            layer.extruders.push(extruder);
        } else if let Some(&extruder) = layers[index].extruders.last() {
            layer.extruders.push(extruder);
        }
        layers.insert(index + 1, layer);
    }
}

fn raft_gap(layers: &mut Vec<LayerTools>, object_bottom_z: f64, max_layer_height: f64) {
    let Some(i) = (0..layers.len() - 1).find(|&i| {
        layers[i].print_z < object_bottom_z + EPSILON
            && layers[i + 1].print_z >= object_bottom_z + EPSILON
    }) else {
        return;
    };
    let Some(object) = (i + 1..layers.len()).find(|&j| layers[j].has_wipe_tower) else {
        return;
    };
    let gap = layers[object].print_z - layers[i].print_z;
    if gap > max_layer_height + EPSILON {
        let print_z = 0.5 * (layers[i].print_z + layers[object].print_z);
        let index = layers.partition_point(|layer| layer.print_z < print_z - EPSILON);
        if (layers[index].print_z - print_z).abs() < EPSILON {
            layers[index].has_wipe_tower = true;
        } else {
            // The new support-only layer keeps the following layer's tool/partitions.
            let layer = LayerTools {
                print_z,
                extruders: vec![layers[index].extruders[0]],
                wipe_tower_partitions: layers[index].wipe_tower_partitions,
                has_wipe_tower: true,
                ..Default::default()
            };
            layers.insert(index, layer);
        }
    }
}

pub(super) fn insert_extruder(layers: &mut [LayerTools], settings: &ProjectSettings) -> bool {
    // `ToolOrdering.cpp:419–440`: belt mode has no separate tower tool.
    let print = &settings.process.print;
    if settings.printer.remaining.belt_printer.0
        || !print.enable_prime_tower.0
        || print.wipe_tower_filament.0 == 0
    {
        return false;
    }
    let tool = (print.wipe_tower_filament.0 - 1) as usize;
    let mut changed = false;
    for layer in layers {
        if layer.wipe_tower_partitions > 0 && !layer.extruders.contains(&tool) {
            layer.extruders.push(tool);
            changed = true;
        }
    }
    changed
}
