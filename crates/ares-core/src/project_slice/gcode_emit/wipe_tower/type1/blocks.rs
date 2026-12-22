//! `WipeTower.cpp:4563–4685`: category blocks, depth propagation, and layer types.
use super::plan::{Layer, Plan};
use crate::geometry::GccIntHashMap;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LayerType {
    Normal,
    Solid,
    Contact,
    AboveContact,
}

fn category_depths(layer: &Layer, layer_index: usize, plan: &Plan) -> GccIntHashMap {
    let ids = &plan.categories;
    let mut categories = GccIntHashMap::default();
    for change in &layer.changes {
        if !plan.needs_ramming(change.old, change.new, layer_index) {
            categories.add(ids[change.new], change.depth);
        } else {
            categories.add(ids[change.old], change.nozzle_depth);
            categories.add(ids[change.new], change.depth - change.nozzle_depth);
        }
    }
    categories
}

fn install_layer(blocks: &mut Vec<Block>, layer: usize, categories: &GccIntHashMap, count: usize) {
    for (category, depth) in categories.iter() {
        let index = blocks
            .iter()
            .position(|b| b.category == category)
            .unwrap_or_else(|| {
                let index = blocks.len();
                blocks.push(Block {
                    category,
                    layer_depths: vec![0.0; count],
                    layer_types: vec![LayerType::Normal; count],
                    finish_depth: vec![0.0; count],
                    depth: 0.0,
                    start: 0.0,
                    current: 0.0,
                    last_filament: None,
                    last_nozzle: None,
                });
                index
            });
        blocks[index].depth = blocks[index].depth.max(depth);
        blocks[index].layer_depths[layer] = depth;
    }
}

fn classify_layers(
    block: &mut Block,
    depths: &[GccIntHashMap],
    used: &[BTreeSet<i32>],
    perimeter: f32,
) {
    let category = block.category;
    for (layer, depth) in depths.iter().enumerate() {
        let here = used[layer].contains(&category);
        let kind = if layer > 0 && here != used[layer - 1].contains(&category) {
            LayerType::Contact
        } else if layer > 0 && block.layer_types[layer - 1] == LayerType::Contact {
            LayerType::AboveContact
        } else if depth.get(category) < block.layer_depths[layer] - perimeter
            && used
                .iter()
                .skip(layer + 1)
                .take(4)
                .any(|upper| upper.contains(&category) != here)
        {
            LayerType::Solid
        } else {
            LayerType::Normal
        };
        block.layer_types[layer] = kind;
    }
}

fn framework(blocks: &mut [Block], layers: &mut [Layer]) {
    for (index, layer) in layers.iter_mut().enumerate().skip(1) {
        layer.depth = 0.0;
        for block in blocks.iter_mut() {
            block.layer_depths[index] = block.layer_depths[0];
            layer.depth += block.layer_depths[index];
        }
    }
}

pub(super) struct Block {
    pub(super) category: i32,
    pub(super) layer_depths: Vec<f32>,
    pub(super) layer_types: Vec<LayerType>,
    pub(super) finish_depth: Vec<f32>,
    pub(super) depth: f32,
    pub(super) start: f32,
    pub(super) current: f32,
    pub(super) last_filament: Option<usize>,
    pub(super) last_nozzle: Option<usize>,
}

impl Plan {
    pub(super) fn generate_blocks(&mut self, classify: bool) {
        let depths = self
            .layers
            .iter()
            .enumerate()
            .map(|(layer_index, layer)| category_depths(layer, layer_index, self))
            .collect::<Vec<_>>();
        self.blocks.clear();
        for (layer, categories) in depths.iter().enumerate() {
            install_layer(&mut self.blocks, layer, categories, self.layers.len());
        }
        for layer in (0..self.layers.len()).rev() {
            self.layers[layer].depth = 0.0;
            for block in &mut self.blocks {
                let upper = block
                    .layer_depths
                    .get(layer + 1)
                    .copied()
                    .unwrap_or(block.layer_depths[layer]);
                block.layer_depths[layer] = block.layer_depths[layer].max(upper);
                self.layers[layer].depth += block.layer_depths[layer];
            }
        }
        if self.framework {
            framework(&mut self.blocks, &mut self.layers);
        }
        if !classify {
            return;
        }
        let Some(mut tool) = self
            .layers
            .iter()
            .find_map(|layer| layer.changes.first())
            .map(|change| change.old)
        else {
            return;
        };
        let categories = &self.categories;
        let used = self
            .layers
            .iter()
            .map(|layer| {
                let Some(last) = layer.changes.last() else {
                    return BTreeSet::from([categories[tool]]);
                };
                tool = last.new;
                layer
                    .changes
                    .iter()
                    .flat_map(|change| [categories[change.old], categories[change.new]])
                    .collect()
            })
            .collect::<Vec<_>>();
        for block in &mut self.blocks {
            classify_layers(block, &depths, &used, self.perimeter);
        }
    }

    pub(super) fn update_depth(&mut self, minimum: f32) {
        self.depth = 0.0;
        let mut start = self.perimeter;
        for block in &mut self.blocks {
            block.depth *= self.spacing;
            block.start = start;
            start += block.depth;
            self.depth += block.depth;
            for depth in &mut block.layer_depths {
                *depth *= self.spacing;
            }
            // Source multiplies every plan depth once per block, not once globally.
            for layer in &mut self.layers {
                layer.depth *= self.spacing;
            }
        }
        if self.depth > 0.0 {
            self.depth += self.perimeter;
        }
        if self.wrapping || self.smooth {
            if self.depth.abs() < 1e-4 {
                self.depth = minimum;
            }
            for layer in &mut self.layers {
                layer.depth = self.depth;
            }
        }
    }
}
