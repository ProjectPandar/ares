//! Per-object sequential layer counts (`GCode.cpp:3499-3531`).

use super::super::raft_schedule;
use super::{EPSILON, Schedule, belt_brim};
use crate::project_slice::{
    belt::brim::BeltBrimPlan, island_print_order::OrderedExtrusionLayer,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};

pub(super) struct Input<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) objects: &'a [Vec<OrderedExtrusionLayer>],
    pub(super) support: &'a [Vec<InstalledSupportLayer>],
    pub(super) belt_brim: &'a [Option<BeltBrimPlan>],
    pub(super) raft: Option<&'a raft_schedule::RaftSchedule>,
    pub(super) belt: bool,
}

/// Collects each print object's object/support/raft/prologue Zs, then applies
/// upstream `sort`, `unique` and adjacent `EPSILON` decrement.
pub(super) fn count(input: Input<'_>) -> Vec<usize> {
    (0..input.objects.len())
        .map(|object_index| deduped_count(object_zs(&input, object_index)))
        .collect()
}

fn object_zs(input: &Input<'_>, object_index: usize) -> Vec<f64> {
    let mut zs = physical_zs(input, object_index);
    zs.extend(support_zs(input, object_index));
    if let Some(Some(brim)) = input.belt_brim.get(object_index) {
        zs.extend(brim.prologue.iter().map(|band| band.print_z));
    }
    if let Some(raft) = input.raft {
        zs.extend(raft_zs(raft, object_index, input.belt));
    }
    zs
}

fn physical_zs(input: &Input<'_>, object_index: usize) -> Vec<f64> {
    let mut physical = input.traversal.objects[object_index].physical_layers();
    if input.belt {
        physical = &physical[..input.objects[object_index].len()];
    }
    physical
        .iter()
        .enumerate()
        .filter_map(|(layer_index, layer)| {
            let prints = !input.belt
                || belt_brim::object_layer_prints_something(
                    input.objects,
                    input.belt_brim,
                    object_index,
                    layer_index,
                );
            prints.then_some(layer.print_z)
        })
        .collect()
}

fn support_zs(input: &Input<'_>, object_index: usize) -> Vec<f64> {
    let layers: &[InstalledSupportLayer] = &input.support[object_index];
    layers
        .iter()
        .filter(|layer| !input.belt || !layer.support_fills.is_empty())
        .map(|layer| layer.print_z)
        .collect()
}

fn raft_zs(raft: &raft_schedule::RaftSchedule, object_index: usize, belt: bool) -> Vec<f64> {
    raft.entries
        .iter()
        .filter(|(_, object, _)| *object == object_index)
        .filter_map(|&(z, object, sentinel)| {
            let layer = sentinel - raft_schedule::RAFT_SENTINEL_BASE;
            let prints = raft.layers[object][layer]
                .islands
                .iter()
                .any(|island| !island.entities.is_empty());
            (!belt || prints).then_some(z)
        })
        .collect()
}

fn deduped_count(mut zs: Vec<f64>) -> usize {
    if zs.is_empty() {
        return 0;
    }
    zs.sort_by(f64::total_cmp);
    zs.dedup();
    let mut count = zs.len();
    for pair in zs.windows(2) {
        if (pair[1] - pair[0]).abs() < EPSILON {
            count -= 1;
        }
    }
    count
}

impl Schedule {
    pub(in crate::project_slice::gcode_emit) fn m73_layer_count(&self) -> usize {
        self.sequential_layer_counts
            .iter()
            .zip(&self.instances)
            .map(|(layers, copies)| layers * copies.len())
            .sum()
    }
}
