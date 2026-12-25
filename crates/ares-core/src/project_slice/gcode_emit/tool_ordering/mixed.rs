//! `ToolOrdering::resolve_mixed_filaments`: whole-layer selection and sublayer groups.

use std::collections::{BTreeMap, BTreeSet};

use super::{LayerTools, layer_index};
use crate::project::raw_settings::RawConfigValue;
use crate::project::region_graph::gradient::supports_per_part;
use crate::project_slice::{
    gcode_emit::wipe_tower_estimate::parse_mixed_components,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
};

mod gradient;
use gradient::{Gradient, parse_start};
mod ratios;
mod volumes;
use volumes::{VolumeLayers, VolumeRuns};

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct Sublayer {
    pub(in crate::project_slice::gcode_emit) print_z: f64,
    pub(in crate::project_slice::gcode_emit) height: f64,
    pub(in crate::project_slice::gcode_emit) flow: f64,
}

pub(in crate::project_slice::gcode_emit) struct MixedSublayerGroup {
    pub(in crate::project_slice::gcode_emit) slot: usize,
    pub(in crate::project_slice::gcode_emit) components: Vec<(usize, Sublayer)>,
    object_components: Vec<(usize, [Sublayer; 2])>,
    volume_components: VolumeLayers,
}

impl MixedSublayerGroup {
    pub(in crate::project_slice::gcode_emit) fn sublayer(
        &self,
        object: usize,
        component: usize,
    ) -> Sublayer {
        self.object_components
            .binary_search_by_key(&object, |&(object, _)| object)
            .map_or(self.components[component].1, |index| {
                self.object_components[index].1[component]
            })
    }

    fn waits_for_lower(&self, tool: usize, remaining: &[usize]) -> bool {
        self.components
            .windows(2)
            .any(|pair| tool == pair[1].0 && remaining.contains(&pair[0].0))
    }
}

#[derive(Default)]
pub(super) struct MixedFilaments {
    slots: Vec<Option<Slot>>,
    mixed_ids: Vec<usize>,
}

struct Slot {
    components: Vec<usize>,
    ratios: Vec<f64>,
    deficits: Vec<i64>,
    split_fixed: bool,
    gradient_start: Option<f64>,
    gradient: Option<Gradient>,
    volumes: Option<VolumeRuns>,
    owners: BTreeMap<usize, Vec<usize>>,
    last_z: Option<f64>,
    last_relevant_z: f64,
}

impl MixedFilaments {
    pub(super) fn from_config(traversal: &PreparedPostClassicTraversal) -> Self {
        let raw = &traversal.project.documents().project_settings_raw;
        let settings = &traversal.resolved.views.full;
        let print = &settings.process.print;
        let sublayers = print.enable_mixed_color_sublayer.0;
        let supports_per_part = supports_per_part(settings);
        let Some(flags) = raw.get("filament_is_mixed") else {
            return Self::default();
        };
        let is_mixed = |index| {
            flags
                .element(index)
                .and_then(RawConfigValue::token)
                .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
        };
        let mixed_ids: Vec<_> = (0..flags.len()).filter(|&id| is_mixed(id)).collect();
        if mixed_ids.is_empty() {
            return Self::default();
        }
        let wire = |key, index| {
            raw.get(key)
                .and_then(|values| values.element(index))
                .and_then(RawConfigValue::token)
                .unwrap_or_default()
        };
        Self {
            mixed_ids,
            slots: (0..flags.len())
                .map(|index| {
                    if !is_mixed(index) {
                        return None;
                    }
                    let components =
                        parse_mixed_components(&wire("filament_mixed_components", index))
                            .into_iter()
                            .map(|id| {
                                let id = id.checked_sub(1)? as usize;
                                (id < flags.len() && !is_mixed(id)).then_some(id)
                            })
                            .collect::<Option<Vec<_>>>()?;
                    let count = components.len();
                    if count < 2 {
                        return None;
                    }
                    let enabled = |key| matches!(wire(key, index).as_str(), "1" | "true");
                    let per_part = enabled("filament_mixed_gradient_per_part");
                    let gradient_enabled = enabled("filament_mixed_gradient");
                    let two_tools = count == 2 && components[0] != components[1];
                    let range = wire("filament_mixed_gradient_range", index);
                    let gradient_start =
                        (count == 2 && gradient_enabled).then(|| parse_start(&range));
                    let curve = (sublayers
                        && two_tools
                        && gradient_enabled
                        && (!per_part || supports_per_part))
                        .then(|| wire("filament_mixed_gradient_curve", index));
                    let gradient = curve.and_then(|curve| Gradient::new(&range, &curve));
                    let split_fixed = sublayers
                        && !gradient_enabled
                        && components
                            .iter()
                            .enumerate()
                            .all(|(index, tool)| !components[..index].contains(tool));
                    if sublayers && gradient.is_none() && !split_fixed {
                        return None;
                    }
                    let ratios = ratios::parse(
                        &wire("filament_mixed_sublayer_ratios", index),
                        count,
                        split_fixed,
                    )?;
                    let volumes = (gradient.is_some() && per_part).then(VolumeRuns::default);
                    Some(Slot {
                        components,
                        ratios,
                        deficits: vec![0; count],
                        split_fixed,
                        gradient_start,
                        gradient,
                        volumes,
                        owners: BTreeMap::new(),
                        last_z: None,
                        last_relevant_z: 0.0,
                    })
                })
                .collect(),
        }
    }

    pub(super) fn record_object(&mut self, object: usize, layer: usize, filaments: &[usize]) {
        if self.slots.is_empty() {
            return;
        }
        for &filament in filaments {
            let Some(Some(slot)) = filament
                .checked_sub(1)
                .and_then(|id| self.slots.get_mut(id))
            else {
                continue;
            };
            let present = slot.owners.entry(object).or_default();
            if slot.gradient.is_some() && present.last() != Some(&layer) {
                present.push(layer);
            }
        }
    }

    pub(super) fn resolve(
        mut self,
        layers: &mut [LayerTools],
        traversal: &PreparedPostClassicTraversal,
    ) -> Vec<usize> {
        // ToolOrdering.cpp:2261–2271 captures layer membership before expansion.
        self.mixed_ids
            .retain(|id| layers.iter().any(|layer| layer.extruders.contains(id)));
        if self.slots.iter().all(Option::is_none) || layers.is_empty() {
            return self.mixed_ids;
        }
        let mut relevant = Vec::new();
        for (logical, slot) in self.slots.iter_mut().enumerate() {
            let Some(slot) = slot else { continue };
            relevant.push(slot.prepare_runs(logical, layers, traversal));
        }
        let mut prev_z = 0.0;
        for (index, layer) in layers.iter_mut().enumerate() {
            self.resolve_layer(layer, prev_z, index);
            for (slot, _) in self
                .slots
                .iter_mut()
                .flatten()
                .zip(&relevant)
                .filter(|(_, layers)| layers.contains(&index))
            {
                slot.last_relevant_z = layer.print_z;
            }
            prev_z = layer.print_z;
        }
        self.mixed_ids
    }

    fn resolve_layer(&mut self, layer: &mut LayerTools, prev_z: f64, index: usize) {
        for tool in &mut layer.extruders {
            let Some(Some(slot)) = self.slots.get_mut(*tool) else {
                continue;
            };
            let base = slot.last_z.map_or(prev_z, |z| z.max(slot.last_relevant_z));
            let height = layer.print_z - base;
            let height = if height > 0.0 { height } else { 0.2 };
            slot.last_z = Some(layer.print_z);
            match slot.resolve(*tool, layer.print_z, height, index) {
                LayerMix::Whole(physical) => {
                    layer.mixed_resolution.push((*tool, physical));
                    *tool = physical;
                }
                LayerMix::Split(group) => {
                    *tool = group.components[0].0;
                    layer.mixed_sublayers.push(group);
                }
            }
        }
        layer.extruders.extend(
            layer
                .mixed_sublayers
                .iter()
                .flat_map(|group| group.components[1..].iter().map(|&(tool, _)| tool)),
        );
        layer.extruders.sort_unstable();
        layer.extruders.dedup();
    }
}

enum LayerMix {
    Whole(usize),
    Split(MixedSublayerGroup),
}

impl Slot {
    fn prepare_runs(
        &mut self,
        logical: usize,
        layers: &[LayerTools],
        traversal: &PreparedPostClassicTraversal,
    ) -> BTreeSet<usize> {
        let mut slot_layers = BTreeSet::new();
        for (&object, present) in &self.owners {
            let model_layers = traversal.objects[object]
                .physical_layers()
                .iter()
                .map(|layer| layer_index(layers, layer.print_z))
                .collect::<BTreeSet<_>>();
            if let Some(gradient) = &mut self.gradient {
                gradient.prepare_object(object, present, &model_layers);
            }
            slot_layers.extend(model_layers);
        }
        if let Some(gradient) = &mut self.gradient {
            gradient.prepare_runs(logical, layers, &slot_layers);
        }
        if let Some(volumes) = &mut self.volumes {
            volumes.prepare(layers, traversal);
        }
        slot_layers
    }

    fn resolve(&mut self, slot: usize, print_z: f64, height: f64, index: usize) -> LayerMix {
        if index == 0 || (!self.split_fixed && self.gradient.is_none()) {
            let start = (index == 0).then_some(self.gradient_start).flatten();
            return LayerMix::Whole(self.select(height, start));
        }
        if self.split_fixed {
            let mut components = self
                .components
                .iter()
                .zip(&self.ratios)
                .map(|(&tool, ratio)| {
                    let sub_height = ratio * height;
                    (
                        tool,
                        Sublayer {
                            print_z,
                            height: sub_height,
                            flow: sub_height / height,
                        },
                    )
                })
                .collect::<Vec<_>>();
            components.sort_unstable_by_key(|&(tool, _)| tool);
            let base_z = print_z - height;
            let mut cumulative_height = 0.0;
            for (_, sublayer) in &mut components {
                sublayer.print_z = base_z + cumulative_height + sublayer.height;
                cumulative_height += sublayer.height;
            }
            return LayerMix::Split(MixedSublayerGroup {
                slot,
                components,
                object_components: Vec::new(),
                volume_components: Vec::new(),
            });
        }
        let components = [self.components[0], self.components[1]];
        let reversed = components[0] > components[1];
        let sublayers = |ratios: [f64; 2]| {
            let mut heights = ratios.map(|ratio| ratio * height);
            if reversed {
                heights.swap(0, 1);
            }
            let mut z = print_z - height;
            heights.map(|height_part| {
                z += height_part;
                Sublayer {
                    print_z: z,
                    height: height_part,
                    flow: height_part / height,
                }
            })
        };
        let mut tools = components;
        tools.sort_unstable();
        let gradient = self.gradient.as_mut().unwrap();
        let collapse = !self.volumes.as_ref().is_some_and(VolumeRuns::active);
        let ratio = match gradient.next(components, collapse) {
            Ok(ratio) => ratio,
            Err(dominant) => return LayerMix::Whole(dominant),
        };
        let gradient_sublayers = |ratio| sublayers([ratio, 1.0 - ratio]);
        let volume_components = self.volumes.as_mut().map_or_else(Vec::new, |volumes| {
            volumes.sublayers(
                (index, print_z, height),
                components,
                gradient,
                gradient_sublayers,
            )
        });
        let object_components = gradient
            .take_object_ratios(index)
            .into_iter()
            .map(|(object, ratio)| (object, gradient_sublayers(ratio)))
            .collect();
        let [lower, upper] = gradient_sublayers(ratio);
        LayerMix::Split(MixedSublayerGroup {
            slot,
            components: vec![(tools[0], lower), (tools[1], upper)],
            object_components,
            volume_components,
        })
    }

    fn select(&mut self, height: f64, gradient_start: Option<f64>) -> usize {
        let height = (height * 1e6).round() as i64;
        let first = gradient_start.map(|start| [start, 1.0 - start]);
        let ratios = first.as_ref().map_or(self.ratios.as_slice(), |r| &r[..]);
        let mut selected = 0;
        for (index, &ratio) in ratios.iter().enumerate() {
            self.deficits[index] += (ratio * height as f64).round() as i64;
            if self.deficits[index] > self.deficits[selected] {
                selected = index;
            }
        }
        self.deficits[selected] -= height;
        self.components[selected]
    }
}

/// `ToolOrdering.cpp:2750–2828`: retain flush-order priority among ready components.
pub(super) fn enforce_component_order(layers: &mut [LayerTools]) {
    for layer in layers
        .iter_mut()
        .filter(|layer| !layer.mixed_sublayers.is_empty())
    {
        let mut remaining = std::mem::take(&mut layer.extruders);
        layer.extruders.reserve(remaining.len());
        while !remaining.is_empty() {
            let next = remaining
                .iter()
                .position(|&tool| {
                    !layer
                        .mixed_sublayers
                        .iter()
                        .any(|group| group.waits_for_lower(tool, &remaining))
                })
                .expect("ascending component constraints are acyclic");
            layer.extruders.push(remaining.remove(next));
        }
    }
}
