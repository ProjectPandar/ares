// Ports rendering-neutral data from AGPL-licensed OrcaSlicer `src/libvgcode/src/Layers.hpp` and `src/Layers.cpp`.

use crate::{GCodeExtrusionRole, Interval, MoveType, PathVertex, Range, TimeMode};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layers {
    items: Vec<Item>,
    view_range: Range,
    open_options: Vec<usize>,
    tool_changed: bool,
}

impl Layers {
    pub fn update(&mut self, vertex: &PathVertex, vertex_id: u32) {
        if self.items.is_empty() || vertex.layer_id as usize == self.items.len() {
            let mut item = Item::default();
            if is_z_capturing_extrusion(vertex) {
                item.z = vertex.position[2];
            }
            item.range.set(vertex_id as usize, vertex_id as usize);
            item.times = vertex.times;
            self.items.push(item);
        } else {
            let item = self.items.last_mut().expect("layers has a last item");
            if is_z_capturing_extrusion(vertex) && item.z != vertex.position[2] {
                item.z = vertex.position[2];
            }
            item.range.set_max(vertex_id as usize);
            for i in 0..TimeMode::COUNT {
                item.times[i] += vertex.times[i];
            }
        }
        self.update_colorprint_options(vertex);
    }

    fn update_colorprint_options(&mut self, vertex: &PathVertex) {
        if vertex.move_type == MoveType::ToolChange {
            for layer in self.open_options.drain(..) {
                self.items[layer].colorprint_options -= 1;
            }
            self.tool_changed = true;
        } else if vertex.move_type == MoveType::Extrude {
            self.open_options.clear();
            self.tool_changed = false;
        } else if is_colorprint_option(vertex) && !self.tool_changed {
            let item = self.items.last_mut().expect("layers has a last item");
            item.colorprint_options += 1;
            self.open_options.push(self.items.len() - 1);
        }
    }

    pub fn reset(&mut self) {
        self.items.clear();
        self.view_range.reset();
        self.open_options.clear();
        self.tool_changed = false;
    }

    pub fn empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn get_times(&self, mode: TimeMode) -> Vec<f32> {
        self.iter_times(mode).collect()
    }

    pub fn iter_times(&self, mode: TimeMode) -> impl Iterator<Item = f32> + '_ {
        let index = mode.index();
        self.items.iter().map(move |item| item.times[index])
    }

    pub fn get_zs(&self) -> Vec<f32> {
        self.iter_zs().collect()
    }

    pub fn iter_zs(&self) -> impl Iterator<Item = f32> + '_ {
        self.items.iter().map(|item| item.z)
    }

    pub fn get_layer_time(&self, mode: TimeMode, layer_id: usize) -> f32 {
        self.items
            .get(layer_id)
            .map_or(0.0, |item| item.times[mode.index()])
    }

    pub fn get_layer_z(&self, layer_id: usize) -> f32 {
        self.items.get(layer_id).map_or(0.0, |item| item.z)
    }

    /// `Layers::get_layer_id_at` (`Layers.cpp:74-78`): `std::upper_bound` on
    /// ascending layer Z.
    pub fn get_layer_id_at(&self, z: f32) -> usize {
        self.items.partition_point(|item| item.z <= z)
    }

    pub fn get_view_range(&self) -> Interval {
        self.view_range.get()
    }

    pub fn set_view_range_interval(&mut self, range: Interval) {
        self.set_view_range(range[0], range[1]);
    }

    pub fn set_view_range(&mut self, min: usize, max: usize) {
        self.view_range.set(min, max);
    }

    pub fn layer_contains_colorprint_options(&self, layer_id: usize) -> bool {
        self.items
            .get(layer_id)
            .is_some_and(|item| item.colorprint_options > 0)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Item {
    z: f32,
    range: Range,
    times: [f32; TimeMode::COUNT],
    colorprint_options: u32,
}

fn is_z_capturing_extrusion(vertex: &PathVertex) -> bool {
    vertex.move_type == MoveType::Extrude && vertex.role != GCodeExtrusionRole::Custom
}

fn is_colorprint_option(vertex: &PathVertex) -> bool {
    matches!(
        vertex.move_type,
        MoveType::PausePrint | MoveType::CustomGCode
    )
}
