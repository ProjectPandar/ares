//! `MultiNozzleUtils.cpp:16-456`: layered filament → nozzle result.

use super::NozzleGroup;

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::project_slice::gcode_emit) struct LayeredNozzleGroupResult {
    default_map: Vec<i32>,
    layer_maps: Vec<Vec<i32>>,
    sequences: Vec<Vec<usize>>,
    used: Vec<usize>,
    nozzles: Vec<NozzleGroup>,
    support_dynamic: bool,
}

impl LayeredNozzleGroupResult {
    pub(super) fn layer_maps(&self) -> &[Vec<i32>] {
        &self.layer_maps
    }

    pub(super) fn single(map: Vec<i32>, nozzles: &[NozzleGroup], used: &[usize]) -> Option<Self> {
        if map.is_empty() || nozzles.is_empty() {
            return None;
        }
        Some(Self {
            default_map: map,
            nozzles: nozzles.to_vec(),
            used: used.to_vec(),
            ..Self::default()
        })
    }

    pub(super) fn layered(
        layer_maps: Vec<Vec<i32>>,
        nozzles: &[NozzleGroup],
        used: &[usize],
        sequences: Vec<Vec<usize>>,
    ) -> Option<Self> {
        if layer_maps.is_empty() || nozzles.is_empty() {
            return None;
        }
        let support_dynamic = used
            .iter()
            .any(|&filament| filament_is_dynamic(filament, &layer_maps));
        let default_map = layer_maps.first().cloned().unwrap_or_default();
        Some(Self {
            default_map,
            layer_maps,
            sequences,
            used: used.to_vec(),
            nozzles: nozzles.to_vec(),
            support_dynamic,
        })
    }

    pub(in crate::project_slice::gcode_emit) fn is_dynamic(&self) -> bool {
        self.support_dynamic
    }

    pub(in crate::project_slice::gcode_emit) fn default_map(&self) -> &[i32] {
        &self.default_map
    }

    pub(in crate::project_slice::gcode_emit) fn layer_map(&self, layer_id: i32) -> &[i32] {
        usize::try_from(layer_id)
            .ok()
            .and_then(|layer| self.layer_maps.get(layer))
            .map_or(self.default_map.as_slice(), Vec::as_slice)
    }

    pub(in crate::project_slice::gcode_emit) fn nozzle_for_filament(
        &self,
        filament: usize,
        layer_id: i32,
    ) -> Option<&NozzleGroup> {
        let id = usize::try_from(*self.layer_map(layer_id).get(filament)?).ok()?;
        self.nozzles.get(id)
    }

    pub(in crate::project_slice::gcode_emit) fn extruder_id(
        &self,
        filament: usize,
        layer_id: i32,
    ) -> i32 {
        self.nozzle_for_filament(filament, layer_id)
            .map_or(-1, |nozzle| nozzle.extruder as i32)
    }

    pub(in crate::project_slice::gcode_emit) fn nozzle_id(
        &self,
        filament: usize,
        layer_id: i32,
    ) -> i32 {
        self.nozzle_for_filament(filament, layer_id)
            .map_or(-1, |nozzle| nozzle.group_id as i32)
    }

    pub(in crate::project_slice::gcode_emit) fn same_extruder(
        &self,
        first: usize,
        second: usize,
        layer_id: i32,
    ) -> bool {
        match (
            self.nozzle_for_filament(first, layer_id),
            self.nozzle_for_filament(second, layer_id),
        ) {
            (Some(a), Some(b)) => a.extruder == b.extruder,
            _ => false,
        }
    }

    pub(in crate::project_slice::gcode_emit) fn same_nozzle(
        &self,
        first: usize,
        second: usize,
        layer_id: i32,
    ) -> bool {
        match (
            self.nozzle_for_filament(first, layer_id),
            self.nozzle_for_filament(second, layer_id),
        ) {
            (Some(a), Some(b)) => a.group_id == b.group_id,
            _ => false,
        }
    }

    pub(in crate::project_slice::gcode_emit) fn first_nozzle_for_filament(
        &self,
        filament: usize,
    ) -> Option<&NozzleGroup> {
        if !self.support_dynamic {
            return self.nozzle_for_filament(filament, -1);
        }
        for layer in 0..self.layer_maps.len() {
            if !self.used_at_layer(layer).contains(&filament) {
                continue;
            }
            if let Some(nozzle) = self.nozzle_for_filament(filament, layer as i32) {
                return Some(nozzle);
            }
        }
        None
    }

    fn used_at_layer(&self, layer: usize) -> &[usize] {
        if self.layer_maps.is_empty() {
            return &self.used;
        }
        self.sequences.get(layer).map_or(&[], Vec::as_slice)
    }

    pub(in crate::project_slice::gcode_emit) fn extruder_map_1based(
        &self,
        layer_id: i32,
    ) -> Vec<i32> {
        self.layer_map(layer_id)
            .iter()
            .map(|&nozzle| {
                usize::try_from(nozzle)
                    .ok()
                    .and_then(|id| self.nozzles.get(id))
                    .map_or(0, |group| group.extruder as i32 + 1)
            })
            .collect()
    }

    pub(in crate::project_slice::gcode_emit) fn used_filaments(&self) -> &[usize] {
        &self.used
    }

    pub(in crate::project_slice::gcode_emit) fn nozzles_for_filament(
        &self,
        filament: usize,
    ) -> Vec<&NozzleGroup> {
        if !self.support_dynamic {
            return self.nozzle_for_filament(filament, -1).into_iter().collect();
        }
        let mut ids = std::collections::BTreeSet::new();
        for map in &self.layer_maps {
            if let Some(&nozzle) = map.get(filament)
                && nozzle >= 0
            {
                ids.insert(nozzle);
            }
        }
        ids.into_iter()
            .filter_map(|id| usize::try_from(id).ok().and_then(|id| self.nozzles.get(id)))
            .collect()
    }
}

/// `MultiNozzleUtils.cpp:65–116`: carry-forward/back-fill per-layer maps.
fn filament_is_dynamic(filament: usize, layer_maps: &[Vec<i32>]) -> bool {
    let mut nozzles = layer_maps
        .iter()
        .filter_map(|map| map.get(filament).copied().filter(|&nozzle| nozzle >= 0));
    let Some(first) = nozzles.next() else {
        return false;
    };
    nozzles.any(|nozzle| nozzle != first)
}

pub(super) fn normalize_map_per_layer(layer_maps: &mut [Vec<i32>], layer_filaments: &[Vec<usize>]) {
    if layer_maps.is_empty() {
        return;
    }
    let filament_count = layer_maps.iter().map(Vec::len).max().unwrap_or(0);
    let mut last_used = vec![-1_i32; filament_count];
    let mut first_nozzle = vec![-1_i32; filament_count];
    let mut first_layer = vec![None::<usize>; filament_count];
    for (layer_id, layer_map) in layer_maps.iter_mut().enumerate() {
        let used = layer_filaments.get(layer_id).map_or(&[][..], Vec::as_slice);
        for (filament, cell) in layer_map.iter_mut().enumerate() {
            let layer_used = used.contains(&filament);
            if !layer_used && last_used[filament] >= 0 {
                *cell = last_used[filament];
            }
            if !layer_used {
                continue;
            }
            last_used[filament] = *cell;
            if first_layer[filament].is_none() {
                first_nozzle[filament] = *cell;
                first_layer[filament] = Some(layer_id);
            }
        }
    }
    for (layer_id, layer_map) in layer_maps.iter_mut().enumerate() {
        for filament in 0..layer_map.len() {
            if let Some(first) = first_layer[filament]
                && layer_id < first
            {
                layer_map[filament] = first_nozzle[filament];
            }
        }
    }
}
