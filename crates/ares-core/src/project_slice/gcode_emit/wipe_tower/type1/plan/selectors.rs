use super::category::CategoryDepth;
use super::{Change, Plan};
use crate::Nullable;
use crate::geometry::GccIntHashMap;
use crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult;
use std::collections::BTreeMap;

impl Plan {
    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn extruder_id(
        &self,
        tool: usize,
        layer: usize,
    ) -> i32 {
        let layer = i32::try_from(layer).unwrap_or(i32::MAX);
        if let Some(layered) = &self.layered {
            layered.extruder_id(tool, layer)
        } else {
            self.head_map.get(tool).map_or(-1, |&head| head as i32)
        }
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn nozzle_id(
        &self,
        tool: usize,
        layer: usize,
    ) -> i32 {
        let layer = i32::try_from(layer).unwrap_or(i32::MAX);
        if let Some(layered) = &self.layered {
            layered.nozzle_id(tool, layer)
        } else {
            self.gcode_nozzle_map
                .get(tool)
                .copied()
                .unwrap_or(-1)
                .try_into()
                .unwrap_or(-1)
        }
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn same_extruder(
        &self,
        old: usize,
        new: usize,
        layer: usize,
    ) -> bool {
        let layer = i32::try_from(layer).unwrap_or(i32::MAX);
        if let Some(layered) = &self.layered {
            layered.same_extruder(old, new, layer)
        } else {
            self.head_map[old] == self.head_map[new]
        }
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn same_nozzle(
        &self,
        old: usize,
        new: usize,
        layer: usize,
    ) -> bool {
        let layer = i32::try_from(layer).unwrap_or(i32::MAX);
        if let Some(layered) = &self.layered {
            layered.same_nozzle(old, new, layer)
        } else {
            self.same_extruder(old, new, layer as usize)
                && self.nozzle_map[old] == self.nozzle_map[new]
        }
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn needs_ramming(
        &self,
        old: usize,
        new: usize,
        layer: usize,
    ) -> bool {
        !self.same_nozzle(old, new, layer)
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn layered_nozzle(
        &self,
        filament: usize,
        layer: i32,
    ) -> Option<(i32, i32)> {
        let nozzle = self
            .layered
            .as_ref()?
            .nozzle_for_filament(filament, layer)?;
        Some((nozzle.extruder as i32, nozzle.group_id as i32))
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn has_layered_group(
        &self,
    ) -> bool {
        self.layered.is_some()
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn dynamic_map(&self) -> bool {
        self.layered
            .as_ref()
            .is_some_and(LayeredNozzleGroupResult::is_dynamic)
    }

    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn reverse_travel_time(
        &self,
        old: usize,
        new: usize,
        layer: usize,
    ) -> Option<f32> {
        let member = usize::from(self.same_extruder(old, new, layer));
        let time = self.ramming[old].time[member];
        (time > 1e-4 && self.ramming[old].length[member] > 1e-4).then_some(time)
    }

    pub(super) fn record_nozzle_depth(
        &self,
        change: &Change,
        layer: usize,
        (depths, order): (&mut BTreeMap<i32, CategoryDepth>, &mut GccIntHashMap),
    ) {
        if !self.needs_ramming(change.old, change.new, layer) {
            return;
        }
        let source = self.filament_categories[change.old];
        order.add(source, 0.0);
        let depth = depths.entry(source).or_default();
        depth.ramming = true;
        depth.reverse |= self
            .reverse_travel_time(change.old, change.new, layer)
            .is_some();
        depth.layer += change.nozzle_depth;
    }

    // WipeTower.cpp:4496–4507: record both ends of each planned change per physical head.
    pub(super) fn set_nozzle_last_layer_id(&mut self) {
        let updates = self
            .layers
            .iter()
            .enumerate()
            .flat_map(|(layer, plan)| {
                plan.changes
                    .iter()
                    .flat_map(|change| [change.old, change.new])
                    .map(move |tool| (layer, tool))
            })
            .filter_map(|(layer, tool)| {
                let extruder = self.extruder_id(tool, layer);
                (extruder >= 0).then_some((layer, extruder as usize))
            })
            .collect::<Vec<_>>();
        for (layer, extruder) in updates {
            if let Some(last) = self.last_change_layer.get_mut(extruder) {
                *last = Some(layer);
            }
        }
    }

    // WipeTower.cpp:5528–5533: a nil height (Native NaN) never rejects a layer.
    pub(in crate::project_slice::gcode_emit::wipe_tower::type1) fn is_valid_last_layer(
        &self,
        tool: usize,
        layer: usize,
        z: f32,
    ) -> bool {
        let extruder = self.extruder_id(tool, layer);
        if extruder < 0 {
            return true;
        }
        let extruder = extruder as usize;
        !(self.last_change_layer.get(extruder) == Some(&Some(layer))
            && matches!(self.printable_height.0.get(extruder),
                Some(Nullable::Value(height)) if f64::from(z) > height.0))
    }
}
