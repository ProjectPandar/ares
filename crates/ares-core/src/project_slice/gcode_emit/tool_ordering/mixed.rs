//! `ToolOrdering::resolve_mixed_filaments`: whole-layer deficit round-robin.

use std::collections::BTreeSet;

use super::{LayerTools, layer_index};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::project_slice::{
    gcode_emit::wipe_tower_estimate::parse_mixed_components,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
};

#[derive(Default)]
pub(super) struct MixedFilaments(Vec<Option<Slot>>);

struct Slot {
    components: Vec<usize>,
    ratios: Vec<f64>,
    deficits: Vec<i64>,
    owners: BTreeSet<usize>,
    last_z: Option<f64>,
    last_relevant_z: f64,
}

impl MixedFilaments {
    pub(super) fn from_config(raw: &ProjectSettingsRaw, sublayers: bool) -> Self {
        if sublayers {
            return Self::default();
        }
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
                    let ratios = ratios(&wire("filament_mixed_sublayer_ratios", index), count);
                    Some(Slot {
                        components,
                        ratios,
                        deficits: vec![0; count],
                        owners: BTreeSet::new(),
                        last_z: None,
                        last_relevant_z: 0.0,
                    })
                })
                .collect(),
        )
    }

    pub(super) fn record_object(&mut self, object: usize, filaments: &[usize]) {
        if self.0.is_empty() {
            return;
        }
        for &filament in filaments {
            if let Some(Some(slot)) = filament.checked_sub(1).and_then(|id| self.0.get_mut(id)) {
                slot.owners.insert(object);
            }
        }
    }

    pub(super) fn resolve(
        mut self,
        layers: &mut [LayerTools],
        traversal: &PreparedPostClassicTraversal,
    ) {
        if self.0.is_empty() {
            return;
        }
        let relevant: Vec<BTreeSet<_>> = self
            .0
            .iter()
            .flatten()
            .map(|slot| {
                slot.owners
                    .iter()
                    .flat_map(|&object| traversal.objects[object].physical_layers())
                    .map(|layer| layer_index(layers, layer.print_z))
                    .collect()
            })
            .collect();
        let mut prev_z = 0.0;
        for (index, layer) in layers.iter_mut().enumerate() {
            self.resolve_layer(layer, prev_z);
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

    fn resolve_layer(&mut self, layer: &mut LayerTools, prev_z: f64) {
        for tool in &mut layer.extruders {
            let Some(Some(slot)) = self.0.get_mut(*tool) else {
                continue;
            };
            let base = slot.last_z.map_or(prev_z, |z| z.max(slot.last_relevant_z));
            let height = layer.print_z - base;
            let height = if height > 0.0 { height } else { 0.2 };
            let resolved = slot.select(height);
            layer.mixed_resolution.push((*tool, resolved));
            *tool = resolved;
            slot.last_z = Some(layer.print_z);
        }
        layer.extruders.sort_unstable();
        layer.extruders.dedup();
    }
}

impl Slot {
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
