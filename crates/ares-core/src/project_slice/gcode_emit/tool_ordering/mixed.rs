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
use gradient::LinearGradient;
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
    pub(in crate::project_slice::gcode_emit) components: [(usize, Sublayer); 2],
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
        let [(lower, _), (upper, _)] = self.components;
        tool == upper && remaining.contains(&lower)
    }
}

#[derive(Default)]
pub(super) struct MixedFilaments(Vec<Option<Slot>>);

struct Slot {
    components: Vec<usize>,
    ratios: Vec<f64>,
    deficits: Vec<i64>,
    gradient: Option<LinearGradient>,
    volumes: Option<VolumeRuns>,
    owners: BTreeMap<usize, Vec<usize>>,
    last_z: Option<f64>,
    last_relevant_z: f64,
}

impl MixedFilaments {
    pub(super) fn from_config(traversal: &PreparedPostClassicTraversal) -> Self {
        let raw = &traversal.project.documents().project_settings_raw;
        let settings = &traversal.resolved.views.full;
        let sublayers = settings.process.print.enable_mixed_color_sublayer.0;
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
        if !(0..flags.len()).any(is_mixed) {
            return Self::default();
        }
        let wire = |key, index| {
            raw.get(key)
                .and_then(|values| values.element(index))
                .and_then(RawConfigValue::token)
                .unwrap_or_default()
        };
        Self(
            (0..flags.len())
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
                    let gradient = (sublayers
                        && count == 2
                        && components[0] != components[1]
                        && enabled("filament_mixed_gradient")
                        && wire("filament_mixed_gradient_curve", index).is_empty()
                        && (!per_part || supports_per_part))
                        .then(|| {
                            LinearGradient::new(&wire("filament_mixed_gradient_range", index))
                        });
                    if sublayers && gradient.is_none() {
                        return None;
                    }
                    let ratios = ratios(&wire("filament_mixed_sublayer_ratios", index), count);
                    let volumes = (gradient.is_some() && per_part).then(VolumeRuns::default);
                    Some(Slot {
                        components,
                        ratios,
                        deficits: vec![0; count],
                        gradient,
                        volumes,
                        owners: BTreeMap::new(),
                        last_z: None,
                        last_relevant_z: 0.0,
                    })
                })
                .collect(),
        )
    }

    pub(super) fn record_object(&mut self, object: usize, layer: usize, filaments: &[usize]) {
        if self.0.is_empty() {
            return;
        }
        for &filament in filaments {
            let Some(Some(slot)) = filament.checked_sub(1).and_then(|id| self.0.get_mut(id)) else {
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
    ) {
        if self.0.iter().all(Option::is_none) || layers.is_empty() {
            return;
        }
        let mut relevant = Vec::new();
        for (logical, slot) in self.0.iter_mut().enumerate() {
            let Some(slot) = slot else { continue };
            relevant.push(slot.prepare_runs(logical, layers, traversal));
        }
        let mut prev_z = 0.0;
        for (index, layer) in layers.iter_mut().enumerate() {
            self.resolve_layer(layer, prev_z, index);
            for (slot, _) in self
                .0
                .iter_mut()
                .flatten()
                .zip(&relevant)
                .filter(|(_, layers)| layers.contains(&index))
            {
                slot.last_relevant_z = layer.print_z;
            }
            prev_z = layer.print_z;
        }
    }

    fn resolve_layer(&mut self, layer: &mut LayerTools, prev_z: f64, index: usize) {
        for tool in &mut layer.extruders {
            let Some(Some(slot)) = self.0.get_mut(*tool) else {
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
                .map(|group| group.components[1].0),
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
        let Some(gradient) = &mut self.gradient else {
            return LayerMix::Whole(self.select(height));
        };
        let components = [self.components[0], self.components[1]];
        if index == 0 {
            let start = gradient.start;
            self.ratios.copy_from_slice(&[start, 1.0 - start]);
            return LayerMix::Whole(self.select(height));
        }
        let collapse = !self.volumes.as_ref().is_some_and(VolumeRuns::active);
        let ratio = match gradient.next(components, collapse) {
            Ok(ratio) => ratio,
            Err(dominant) => return LayerMix::Whole(dominant),
        };
        let reversed = components[0] > components[1];
        let sublayers = |ratio: f64| {
            let mut heights = [ratio * height, (1.0 - ratio) * height];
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
        let [lower, upper] = sublayers(ratio);
        let volume_components = self.volumes.as_mut().map_or_else(Vec::new, |volumes| {
            volumes.sublayers((index, print_z, height), components, gradient, sublayers)
        });
        LayerMix::Split(MixedSublayerGroup {
            slot,
            components: [(tools[0], lower), (tools[1], upper)],
            object_components: gradient
                .take_object_ratios(index)
                .into_iter()
                .map(|(object, ratio)| (object, sublayers(ratio)))
                .collect(),
            volume_components,
        })
    }

    fn select(&mut self, height: f64) -> usize {
        let height = (height * 1e6).round() as i64;
        let mut selected = 0;
        for (index, &ratio) in self.ratios.iter().enumerate() {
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

fn ratios(wire: &str, count: usize) -> Vec<f64> {
    let mut ratios: Vec<_> = wire
        .split(',')
        .filter_map(|token| token.trim().parse::<f64>().ok())
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .collect();
    if ratios.len() != count {
        ratios = vec![1.0 / count as f64; count];
    } else {
        let sum: f64 = ratios.iter().sum();
        if (sum - 1.0).abs() > 1e-6 {
            for ratio in &mut ratios {
                *ratio /= sum;
            }
        }
    }
    for ratio in &mut ratios {
        let original = *ratio;
        let mut error = 1.0;
        for denominator in 1..=10 {
            let denominator = f64::from(denominator);
            let candidate = (original * denominator).round() / denominator;
            let candidate_error = (candidate - original).abs();
            if candidate_error < error {
                error = candidate_error;
                *ratio = candidate;
            }
        }
    }
    let sum: f64 = ratios.iter().sum();
    if sum > 0.0 {
        for ratio in &mut ratios {
            *ratio /= sum;
        }
    }
    ratios
}
