//! `GCodeWriter::set_extruders` / `Extruder` private and shared counters.

use super::extruder_state::ExtruderState;
use crate::{
    OrcaFloats, options::GCodeOptions,
    project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult,
};

#[derive(Clone, Copy, Default)]
pub(in crate::project_slice::gcode_emit) struct PrivateState {
    pub(in crate::project_slice::gcode_emit) position: f64,
    pub(in crate::project_slice::gcode_emit) retracted: f64,
    pub(in crate::project_slice::gcode_emit) restart_extra: f64,
    absolute_e: f64,
    e_rounding_carry: f64,
    retracted_flag: bool,
}

#[derive(Clone, Copy, Default)]
struct SharedAxis {
    position: f64,
    retracted: f64,
    retracted_flag: bool,
}

fn physical_slot(physical: usize, count: usize) -> usize {
    if physical < count { physical } else { 0 }
}

impl From<&ExtruderState> for SharedAxis {
    fn from(active: &ExtruderState) -> Self {
        Self {
            position: active.e_position,
            retracted: active.retracted_amount,
            retracted_flag: active.retracted,
        }
    }
}

pub(in crate::project_slice::gcode_emit) struct ExtruderRegistry {
    active_id: usize,
    requested_id: usize,
    ids: Vec<usize>,
    private: Vec<PrivateState>,
    shared: Vec<SharedAxis>,
    physical: Vec<usize>,
    /// `Extruder::m_config_index` (`Extruder.cpp:25,31-35`): starts at `id`,
    /// updated only by `set_extruder` (`GCode.cpp:11052,11386`) and
    /// `process_layer` (`GCode.cpp:6637`).
    config_index: Vec<usize>,
    /// Last filament loaded into each physical extruder — upstream
    /// `m_writer.filament(extruder_id)->id()` (`GCode.cpp:7829`), read by
    /// `set_extruder` before `toolchange` activates the new filament.
    loaded: Vec<Option<usize>>,
    properties: Vec<(f64, f64)>,
}

impl Default for ExtruderRegistry {
    fn default() -> Self {
        Self {
            active_id: 0,
            requested_id: 0,
            ids: vec![0],
            private: vec![PrivateState::default()],
            shared: vec![SharedAxis::default()],
            physical: vec![0],
            config_index: vec![0],
            loaded: vec![None],
            properties: vec![(1.75 * 1.75 * 0.25 * std::f64::consts::PI, 1.24)],
        }
    }
}

impl ExtruderRegistry {
    pub(in crate::project_slice::gcode_emit) fn new(
        mut ids: Vec<usize>,
        config: &GCodeOptions,
        physical_count: usize,
    ) -> Self {
        // `GCodeWriter::set_extruders` sorts its own copy, not the priming order.
        ids.sort_unstable();
        let count = ids.last().map_or(1, |id| id + 1);
        let physical = (0..count)
            .map(|id| {
                config
                    .filament_map
                    .0
                    .get(id)
                    .map_or(0, |value| (value.0 - 1) as usize)
            })
            .collect();
        let properties = (0..count)
            .map(|id| {
                let diameter = float_at(&config.filament_diameter, id, 1.75);
                (
                    diameter * diameter * 0.25 * std::f64::consts::PI,
                    float_at(&config.filament_density, id, 1.24),
                )
            })
            .collect();
        Self {
            active_id: 0,
            requested_id: 0,
            ids,
            private: vec![PrivateState::default(); count],
            shared: vec![SharedAxis::default(); physical_count],
            physical,
            config_index: (0..count).collect(),
            loaded: vec![None; physical_count],
            properties,
        }
    }

    pub(in crate::project_slice::gcode_emit) fn active_config_index(&self) -> usize {
        self.config_index[self.active_id]
    }

    pub(in crate::project_slice::gcode_emit) fn set_active_config_index(&mut self, index: usize) {
        self.config_index[self.active_id] = index;
    }

    pub(in crate::project_slice::gcode_emit) fn ids(&self) -> &[usize] {
        &self.ids
    }

    pub(in crate::project_slice::gcode_emit) fn multiple(&self) -> bool {
        self.ids.last().is_some_and(|&id| id > 0)
    }

    pub(in crate::project_slice::gcode_emit) fn active_id(&self) -> usize {
        self.active_id
    }

    /// Last filament id requested by `set_extruder`, retained for the
    /// persistent `current_*` placeholder values set at the end of
    /// `GCode.cpp:11408-11413` (distinct from the writer's registered
    /// Extruder id after the `lower_bound` lookup).
    pub(in crate::project_slice::gcode_emit) fn requested_id(&self) -> usize {
        self.requested_id
    }

    pub(in crate::project_slice::gcode_emit) fn set_requested(&mut self, id: usize) {
        self.requested_id = id;
    }

    /// `GCodeWriter::toolchange` / `init_extruder`: the first registered
    /// Extruder whose id is not below the requested filament id
    /// (`lower_bound_by_predicate`, `GCodeWriter.cpp:803-806,1667-1675`).
    /// Upstream asserts an exact match and would dereference `end()` in
    /// release for a request above the registered set; clamping to the
    /// last registered id keeps that unported case total.
    pub(in crate::project_slice::gcode_emit) fn registered_for(&self, filament: usize) -> usize {
        self.ids
            .iter()
            .copied()
            .find(|&id| id >= filament)
            .or_else(|| self.ids.last().copied())
            .unwrap_or(filament)
    }

    /// `m_writer.filament()->extruder_id()` (`Extruder.cpp:39-46`): the
    /// active filament's `filament_map` group minus one on this layer; a
    /// filament id beyond the map falls back to 0.
    pub(in crate::project_slice::gcode_emit) fn active_physical(&self) -> usize {
        self.physical[self.active_id]
    }

    /// `GCode.cpp:10900-10918` installs the layer's `filament_map` in the
    /// writer. The shared E position and retraction stay with their head
    /// (`Extruder.cpp:48-130`), so a moved filament continues with the values
    /// of its new head.
    pub(in crate::project_slice::gcode_emit) fn install_layer_heads(
        &mut self,
        group: &LayeredNozzleGroupResult,
        layer_id: i32,
        active: &mut ExtruderState,
        sharing: bool,
    ) {
        let old = self.active_physical();
        for &id in &self.ids {
            self.physical[id] = group
                .nozzle_for_filament(id, layer_id)
                .map_or(0, |nozzle| nozzle.extruder);
        }
        let new = self.active_physical();
        if sharing && new != old {
            let old_slot = physical_slot(old, self.shared.len());
            let new_slot = physical_slot(new, self.shared.len());
            self.shared[old_slot] = SharedAxis::from(&*active);
            let axis = self.shared[new_slot];
            active.e_position = axis.position;
            active.retracted_amount = axis.retracted;
            active.retracted = axis.retracted_flag;
        }
    }

    pub(in crate::project_slice::gcode_emit) fn vector_size(&self) -> usize {
        self.ids.last().map_or(0, |id| id + 1)
    }

    pub(in crate::project_slice::gcode_emit) fn read(
        &self,
        id: usize,
        active: &ExtruderState,
        sharing: bool,
    ) -> PrivateState {
        if id == self.active_id {
            PrivateState {
                position: if sharing {
                    active.private_e_position
                } else {
                    active.e_position
                },
                retracted: if sharing {
                    active.private_retracted
                } else {
                    active.retracted_amount
                },
                restart_extra: active.restart_extra,
                absolute_e: active.filament_used,
                e_rounding_carry: active.e_rounding_carry,
                retracted_flag: active.retracted,
            }
        } else {
            self.private[id]
        }
    }

    /// `GCodeWriter::get_extruder_retracted_length`: read the incoming axis before activation.
    pub(in crate::project_slice::gcode_emit) fn retracted_length(
        &self,
        id: usize,
        active: &ExtruderState,
        sharing: bool,
    ) -> f64 {
        if self.ids.binary_search(&id).is_err() {
            return 0.0;
        }
        if !sharing {
            return self.read(id, active, false).retracted;
        }
        let physical = self.physical[id];
        if physical == self.active_physical() {
            active.retracted_amount
        } else {
            self.shared[physical_slot(physical, self.shared.len())].retracted
        }
    }

    pub(in crate::project_slice::gcode_emit) fn write_position(
        &mut self,
        id: usize,
        position: f64,
        active: &mut ExtruderState,
        sharing: bool,
    ) {
        if id == self.active_id {
            if sharing {
                active.private_e_position = position;
            } else {
                active.e_position = position;
            }
        } else {
            self.private[id].position = position;
        }
    }

    pub(in crate::project_slice::gcode_emit) fn write_retracted(
        &mut self,
        id: usize,
        (retracted, extra): (f64, f64),
        active: &mut ExtruderState,
        sharing: bool,
    ) {
        let (retracted, extra) = if retracted > 1e-4 {
            (retracted, if extra < 1e-4 { 0.0 } else { extra })
        } else {
            (0.0, 0.0)
        };
        if id == self.active_id {
            if sharing {
                active.private_retracted = retracted;
            } else {
                active.retracted_amount = retracted;
                active.retracted = retracted > 0.0;
            }
            active.restart_extra = extra;
        } else {
            self.private[id].retracted = retracted;
            self.private[id].retracted_flag = retracted > 0.0;
            self.private[id].restart_extra = extra;
        }
    }

    pub(in crate::project_slice::gcode_emit) fn activate(
        &mut self,
        id: usize,
        active: &mut ExtruderState,
        sharing: bool,
    ) {
        self.loaded[physical_slot(self.physical[id], self.shared.len())] = Some(id);
        if id == self.active_id {
            return;
        }
        self.private[self.active_id] = self.read(self.active_id, active, sharing);
        if sharing {
            let active_slot = physical_slot(self.physical[self.active_id], self.shared.len());
            self.shared[active_slot] = SharedAxis::from(&*active);
        }
        let next = self.private[id];
        let axis = if sharing {
            self.shared[physical_slot(self.physical[id], self.shared.len())]
        } else {
            SharedAxis {
                position: next.position,
                retracted: next.retracted,
                retracted_flag: next.retracted_flag,
            }
        };
        *active = ExtruderState {
            e_position: axis.position,
            retracted_amount: axis.retracted,
            retracted: axis.retracted_flag,
            private_e_position: next.position,
            private_retracted: next.retracted,
            restart_extra: next.restart_extra,
            filament_used: next.absolute_e,
            e_rounding_carry: next.e_rounding_carry,
        };
        self.active_id = id;
    }

    /// `GCodeWriter::filament(extruder_id)->id()` — filament last loaded
    /// into the physical extruder, `None` when it was never selected
    /// (`GCode.cpp:7829-7830`).
    pub(in crate::project_slice::gcode_emit) fn loaded_filament(
        &self,
        extruder: usize,
    ) -> Option<usize> {
        self.loaded.get(extruder).copied().flatten()
    }

    pub(in crate::project_slice::gcode_emit) fn used_filament(
        &self,
        id: usize,
        active: &ExtruderState,
        sharing: bool,
    ) -> f64 {
        let state = self.read(id, active, sharing);
        if sharing {
            state.absolute_e
        } else {
            state.absolute_e + state.retracted
        }
    }

    pub(in crate::project_slice::gcode_emit) fn statistics(
        &self,
        id: usize,
        active: &ExtruderState,
        active_properties: (f64, f64),
        sharing: bool,
    ) -> (f64, f64) {
        let (volume, density) = self.volume_and_density(id, active, active_properties, sharing);
        (volume, volume * density * 0.001)
    }

    pub(in crate::project_slice::gcode_emit) fn volume_and_density(
        &self,
        id: usize,
        active: &ExtruderState,
        (active_area, active_density): (f64, f64),
        sharing: bool,
    ) -> (f64, f64) {
        let used = self.used_filament(id, active, sharing);
        let (area, density) = if id == self.active_id {
            (active_area, active_density)
        } else {
            self.properties[id]
        };
        (used * area, density)
    }
}

fn float_at(values: &OrcaFloats, id: usize, default: f64) -> f64 {
    values
        .0
        .get(id)
        .or_else(|| values.0.first())
        .map_or(default, |value| value.0)
}
