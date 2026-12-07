//! `TreeSupport.cpp:3251-3400::plan_layer_heights`.

use std::collections::BTreeMap;

use super::nodes::{NodeArena, NodeId};
use crate::project_slice::{layers::PlannedLayer, parameters::SlicingParameters};

const EPSILON: f64 = 0.0001;

pub(super) struct LayerHeightData {
    pub(super) print_z: f64,
    pub(super) height: f64,
    pub(super) object_layer: usize,
}

pub(super) struct HeightInput<'a> {
    pub(super) layers: &'a [PlannedLayer],
    pub(super) slicing: &'a SlicingParameters,
    pub(super) independent: bool,
    pub(super) top_z_distance: f64,
    pub(super) raft_layers: usize,
}

pub(super) fn plan_layer_heights(
    input: &HeightInput<'_>,
    arena: &mut NodeArena,
    contact_nodes: &mut Vec<Vec<NodeId>>,
) -> Vec<LayerHeightData> {
    let heights = if input.independent {
        independent_heights(input, arena, contact_nodes)
    } else {
        input
            .layers
            .iter()
            .enumerate()
            .map(|(object_layer, layer)| LayerHeightData {
                print_z: layer.print_z,
                height: layer.height,
                object_layer,
            })
            .collect()
    };
    let mut redistributed = vec![Vec::new(); input.raft_layers + heights.len()];
    for nodes in contact_nodes.iter() {
        if nodes.is_empty() {
            continue;
        }
        let print_z = arena.nodes[nodes[0]].print_z;
        let mut closest = 0;
        for index in 1..heights.len() {
            if (heights[index].print_z - print_z).abs() < (heights[closest].print_z - print_z).abs()
            {
                closest = index;
            }
        }
        redistributed[closest].extend_from_slice(nodes);
    }
    *contact_nodes = redistributed;
    adjust_gaps(input, &heights, arena, contact_nodes);
    heights
}

fn independent_heights(
    input: &HeightInput<'_>,
    arena: &NodeArena,
    contacts: &[Vec<NodeId>],
) -> Vec<LayerHeightData> {
    let first = &input.layers[0];
    // Preserve Native map<double> ordering for negative belt print-Z values.
    let mut bounds = BTreeMap::from([(ordered_bits(first.print_z), first.height)]);
    let mut z_heights = bounds.clone();
    let object_z = input
        .layers
        .iter()
        .map(|layer| layer.print_z as f32)
        .collect::<Vec<_>>();
    for nodes in contacts.iter().skip(1).filter(|nodes| !nodes.is_empty()) {
        let node = &arena.nodes[nodes[0]];
        bounds
            .entry(ordered_bits(node.print_z))
            .or_insert(node.height);
        bounds
            .entry(ordered_bits(
                (node.print_z - node.height).max(first.print_z),
            ))
            .or_insert(0.0);
    }
    let mut bounds = bounds.into_iter();
    let (previous_bits, _) = bounds.next().expect("first object layer bound");
    let mut previous_z = from_ordered_bits(previous_bits);
    for (next_bits, _) in bounds {
        let next_z = from_ordered_bits(next_bits);
        let distance = next_z - previous_z;
        if distance < input.slicing.min_layer_height - EPSILON {
            continue;
        }
        let count = (distance / input.slicing.max_support_layer_height).ceil() as usize;
        let step = distance / count as f64;
        let mut print_z = previous_z + step;
        for _ in 0..count {
            z_heights.insert(ordered_bits(print_z), step);
            print_z += step;
        }
        previous_z = next_z;
    }
    let mut object_layer = 0;
    z_heights
        .into_iter()
        .map(|(bits, height)| {
            let print_z = from_ordered_bits(bits);
            while object_layer < object_z.len()
                && f64::from(object_z[object_layer]) < print_z - height / 2.0
            {
                object_layer += 1;
            }
            LayerHeightData {
                print_z,
                height,
                object_layer,
            }
        })
        .collect()
}

fn ordered_bits(value: f64) -> i64 {
    let bits = value.to_bits() as i64;
    bits ^ (((bits >> 63) as u64 >> 1) as i64)
}

fn from_ordered_bits(bits: i64) -> f64 {
    let bits = bits ^ (((bits >> 63) as u64 >> 1) as i64);
    f64::from_bits(bits as u64)
}

fn adjust_gaps(
    input: &HeightInput<'_>,
    heights: &[LayerHeightData],
    arena: &mut NodeArena,
    contacts: &[Vec<NodeId>],
) {
    for (layer, nodes) in contacts.iter().enumerate() {
        if nodes.is_empty() {
            continue;
        }
        let original_height = arena.nodes[nodes[0]].height;
        let height = heights[layer].height;
        if (original_height - height).abs() < EPSILON
            || (input.top_z_distance < EPSILON && original_height < EPSILON)
        {
            continue;
        }
        let mut accumulated = 0.0;
        let mut count = 0;
        for lower in heights[..=layer].iter().rev() {
            if lower.height <= EPSILON {
                continue;
            }
            accumulated += lower.height;
            count += 1;
            if accumulated > original_height - EPSILON {
                break;
            }
        }
        for &id in nodes {
            arena.nodes[id].height = height;
            arena.nodes[id].distance_to_top = -count;
        }
    }
}
