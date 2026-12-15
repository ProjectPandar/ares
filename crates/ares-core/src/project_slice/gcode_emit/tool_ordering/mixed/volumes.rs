use std::collections::{BTreeMap, BTreeSet};

use super::{Gradient, LayerTools, MixedFilaments, MixedSublayerGroup, Sublayer, layer_index};
use crate::project_slice::{
    perimeters::classic::traversal::PreparedPostClassicTraversal, region_slices::PostRegion,
};

pub(super) type VolumeKey = (usize, usize);
pub(super) type VolumeLayers = Vec<(VolumeKey, [Option<Sublayer>; 2])>;

#[derive(Default)]
pub(super) struct VolumeRuns {
    present: BTreeMap<VolumeKey, Vec<usize>>,
    layers: BTreeMap<usize, Vec<(VolumeKey, RunPosition)>>,
}

struct RunPosition {
    index: usize,
    len: usize,
}

fn run_positions(run: &[usize]) -> impl Iterator<Item = (usize, RunPosition)> + '_ {
    let len = run.len();
    run.iter()
        .enumerate()
        .map(move |(index, &layer)| (layer, RunPosition { index, len }))
}

impl VolumeRuns {
    pub(super) fn record(&mut self, key: VolumeKey, layer: usize) {
        let present = self.present.entry(key).or_default();
        if present.last() != Some(&layer) {
            present.push(layer);
        }
    }

    pub(super) fn active(&self) -> bool {
        !self.present.is_empty()
    }

    pub(super) fn prepare(
        &mut self,
        layers: &[LayerTools],
        traversal: &PreparedPostClassicTraversal,
    ) {
        // ToolOrdering.cpp:2460–2481, split on absent owner layers, not other objects' Z indices.
        for (&key, present) in &self.present {
            let relevant = traversal.objects[key.0]
                .physical_layers()
                .iter()
                .map(|layer| layer_index(layers, layer.print_z))
                .collect::<BTreeSet<_>>();
            let present = &present[present.partition_point(|&index| index == 0)..];
            let positions = super::gradient::runs(present, &relevant).flat_map(run_positions);
            for (layer, position) in positions {
                self.layers.entry(layer).or_default().push((key, position));
            }
        }
    }

    pub(super) fn sublayers(
        &mut self,
        (layer, print_z, height): (usize, f64, f64),
        components: [usize; 2],
        gradient: &Gradient,
        split: impl Fn(f64) -> [Sublayer; 2],
    ) -> VolumeLayers {
        self.layers
            .remove(&layer)
            .unwrap_or_default()
            .into_iter()
            .map(|(key, run)| {
                let ratio = gradient.ratio(run.index, run.len);
                let dominant = usize::from(ratio < 0.5);
                let passes = if run.index + 1 == run.len
                    && components[dominant] < components[1 - dominant]
                {
                    [
                        Some(Sublayer {
                            print_z,
                            height,
                            flow: 1.0,
                        }),
                        None,
                    ]
                } else {
                    split(ratio).map(Some)
                };
                (key, passes)
            })
            .collect()
    }
}

impl MixedFilaments {
    pub(in crate::project_slice::gcode_emit::tool_ordering) fn has_volume_runs(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|slot| slot.volumes.is_some())
    }

    pub(in crate::project_slice::gcode_emit::tool_ordering) fn record_volumes(
        &mut self,
        object: usize,
        (local, global): (usize, usize),
        regions: &[PostRegion],
    ) {
        // ToolOrdering.cpp:910–943 uses nonempty sliced regions and these five roles.
        for region in regions {
            let Some(volume) = region.gradient_volume_id else {
                continue;
            };
            if region.layers[local].surfaces.is_empty() {
                continue;
            }
            let options = &region.options;
            let roles = [
                options.outer_wall_filament_id.0,
                options.inner_wall_filament_id.0,
                options.sparse_infill_filament_id.0,
                options.top_surface_filament_id.0,
                options.bottom_surface_filament_id.0,
            ];
            for role in roles {
                self.record_volume_on_slot(role, (object, volume), global);
            }
        }
    }

    fn record_volume_on_slot(&mut self, role: i32, key: VolumeKey, layer: usize) {
        if let Some(Some(slot)) = self.slots.get_mut((role as usize).wrapping_sub(1))
            && let Some(volumes) = &mut slot.volumes
        {
            volumes.record(key, layer);
        }
    }
}

impl MixedSublayerGroup {
    pub(in crate::project_slice::gcode_emit) fn volume_sublayers(
        &self,
        object: usize,
        component: usize,
    ) -> impl Iterator<Item = (usize, Option<Sublayer>)> + '_ {
        let start = self
            .volume_components
            .partition_point(|&((owner, _), _)| owner < object);
        self.volume_components[start..]
            .iter()
            .take_while(move |&&((owner, _), _)| owner == object)
            .map(move |&((_, volume), passes)| (volume, passes[component]))
    }
}
