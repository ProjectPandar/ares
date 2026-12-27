//! Per-slot normal-mode machine axis limits and nozzle occupancy tracking
//! (`GCodeProcessor.cpp:204-208,6763-6794,6931-6932,7265-7293,7757-7815`).

use super::ProcessorConfig;
use crate::options::printer_machine_config_index;
use crate::project_slice::gcode_emit::tool_ordering::NozzleGroup;
use crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult;
use crate::{GCodeFlavor, MachineEnvelopeOptions, OrcaFloats, ProjectSettings};

/// Normal-mode (`mode = 0`) per-slot axis max feedrates and accelerations
/// extracted from `machine_max_speed_{x,y,z,e}` and
/// `machine_max_acceleration_{x,y,z,e}` at stride 2 (`slot * 2`).
#[derive(Clone, Debug, Default)]
pub(in crate::project_slice::gcode_emit::processor) struct SlotMachineLimits {
    feedrate: [Vec<f64>; 4],
    acceleration: [Vec<f64>; 4],
    active_slot: usize,
}

impl SlotMachineLimits {
    pub(in crate::project_slice::gcode_emit::processor) fn from_config(
        settings: &ProjectSettings,
        gcode_flavor: GCodeFlavor,
    ) -> Self {
        let defaults;
        let machine = if matches!(
            gcode_flavor,
            GCodeFlavor::MarlinLegacy
                | GCodeFlavor::MarlinFirmware
                | GCodeFlavor::Klipper
                | GCodeFlavor::RepRapFirmware
        ) {
            &settings.printer.machine
        } else {
            defaults = MachineEnvelopeOptions::default();
            &defaults
        };
        Self {
            feedrate: [
                &machine.machine_max_speed_x,
                &machine.machine_max_speed_y,
                &machine.machine_max_speed_z,
                &machine.machine_max_speed_e,
            ]
            .map(normal_slots),
            acceleration: [
                &machine.machine_max_acceleration_x,
                &machine.machine_max_acceleration_y,
                &machine.machine_max_acceleration_z,
                &machine.machine_max_acceleration_e,
            ]
            .map(normal_slots),
            active_slot: 0,
        }
    }

    pub(in crate::project_slice::gcode_emit::processor) fn active_feedrate(&self) -> [f64; 4] {
        std::array::from_fn(|axis| slot_value(&self.feedrate[axis], self.active_slot))
    }

    pub(in crate::project_slice::gcode_emit::processor) fn active_acceleration(&self) -> [f64; 4] {
        std::array::from_fn(|axis| slot_value(&self.acceleration[axis], self.active_slot))
    }

    /// `GCodeProcessor.cpp:7815`: `get_axis_max_jerk_with_jd` reads the
    /// 2-arg slot-`0` `get_axis_max_acceleration(mode, axis)`.
    pub(in crate::project_slice::gcode_emit::processor) fn slot0_acceleration(&self) -> [f32; 4] {
        std::array::from_fn(|axis| slot_value(&self.acceleration[axis], 0) as f32)
    }

    pub(in crate::project_slice::gcode_emit::processor) fn set_active_slot(&mut self, slot: usize) {
        self.active_slot = slot;
    }

    /// `GCodeProcessor.cpp:6763-6766` (M201) and `:6791-6794` (M203):
    /// overwrite every slot's normal-mode entry globally.
    pub(in crate::project_slice::gcode_emit::processor) fn set_all_slots(
        &mut self,
        acceleration: bool,
        axis: usize,
        value: f64,
    ) {
        let slots = if acceleration {
            &mut self.acceleration[axis]
        } else {
            &mut self.feedrate[axis]
        };
        for entry in slots.iter_mut() {
            *entry = value;
        }
    }

    /// `GCodeProcessor.cpp:6931-6932`: Klipper `SET_VELOCITY_LIMIT VELOCITY=`
    /// writes only index `mode` (slot `0`).
    pub(in crate::project_slice::gcode_emit::processor) fn set_slot0_xy_feedrate(
        &mut self,
        value: f64,
    ) {
        for axis in [0, 1] {
            if let Some(first) = self.feedrate[axis].first_mut() {
                *first = value;
            }
        }
    }
}

fn normal_slots(values: &OrcaFloats) -> Vec<f64> {
    values
        .0
        .iter()
        .step_by(2)
        .map(|value| f64::from(value.0 as f32))
        .collect()
}

/// `GCodeProcessor.cpp:204-208`: `get_option_value` at `slot * 2 + 0`,
/// falling back to index `0` when `slot` exceeds the stored slots.
fn slot_value(slots: &[f64], slot: usize) -> f64 {
    slots
        .get(slot)
        .or_else(|| slots.first())
        .copied()
        .unwrap_or(0.0)
}

/// Mirrors `GCodeProcessor::m_nozzle_status_recorder` and
/// `GCodeProcessor::get_machine_config_idx` (`GCodeProcessor.cpp:7265-7293,
/// 7757-7770`).
pub(in crate::project_slice::gcode_emit::processor) struct NozzleSlotTracker<'a> {
    settings: &'a ProjectSettings,
    groups: &'a [NozzleGroup],
    layered: Option<&'a LayeredNozzleGroupResult>,
    published_nozzle_map: Option<&'a crate::OrcaInts>,
    nozzle_in_extruder: [Option<usize>; 64],
}

impl<'a> NozzleSlotTracker<'a> {
    pub(in crate::project_slice::gcode_emit::processor) fn new(
        config: &'a ProcessorConfig<'a>,
    ) -> Self {
        Self {
            settings: config.settings,
            groups: config.nozzle_group_result,
            layered: config.layered_group,
            published_nozzle_map: config.published_nozzle_map,
            nozzle_in_extruder: [None; 64],
        }
    }

    /// `GCodeProcessor.cpp:7265-7290`: resolve target nozzle by explicit
    /// `H<nozzle>` id first, else the filament's first assigned nozzle, and
    /// record occupancy for its physical extruder.
    pub(in crate::project_slice::gcode_emit::processor) fn record_tool(
        &mut self,
        filament: usize,
        explicit_nozzle: Option<usize>,
    ) {
        if self.groups.is_empty() {
            return;
        }
        let target = explicit_nozzle
            .and_then(|id| self.groups.iter().find(|group| group.group_id == id))
            .or_else(|| self.first_nozzle_for_filament(filament));
        if let Some(group) = target
            && group.extruder < self.nozzle_in_extruder.len()
        {
            self.nozzle_in_extruder[group.extruder] = Some(group.group_id);
        }
    }

    /// `GCodeProcessor.cpp:7757-7770`: resolve `m_machine_config_idx` for the
    /// active physical extruder.
    pub(in crate::project_slice::gcode_emit::processor) fn machine_config_idx(
        &self,
        extruder_id: i32,
    ) -> usize {
        if self.groups.is_empty() || extruder_id < 0 {
            return 0;
        }
        let Ok(extruder) = usize::try_from(extruder_id) else {
            return 0;
        };
        let Some(nozzle_id) = self.nozzle_in_extruder.get(extruder).copied().flatten() else {
            return 0;
        };
        let Some(group) = self.groups.iter().find(|group| group.group_id == nozzle_id) else {
            return 0;
        };
        printer_machine_config_index(self.settings, group.process())
    }

    fn first_nozzle_for_filament(&self, filament: usize) -> Option<&'a NozzleGroup> {
        if let Some(layered) = self.layered {
            return layered.nozzles_for_filament(filament).into_iter().next();
        }
        let nozzle_map = self
            .published_nozzle_map
            .unwrap_or(&self.settings.project.gcode.filament_nozzle_map);
        let nozzle_id = nozzle_map
            .0
            .get(filament)
            .and_then(|id| usize::try_from(id.0).ok())
            .or_else(|| {
                self.settings
                    .project
                    .gcode
                    .filament_map
                    .0
                    .get(filament)
                    .and_then(|id| usize::try_from(id.0 - 1).ok())
            })?;
        self.groups.iter().find(|group| group.group_id == nozzle_id)
    }
}
