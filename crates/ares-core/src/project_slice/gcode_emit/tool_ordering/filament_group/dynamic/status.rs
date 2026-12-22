//! `MultiNozzleUtils.cpp:665–720`: physical nozzle occupancy recorder.

//! `MultiNozzleUtils.cpp:665–720`: physical nozzle occupancy recorder.

use std::collections::BTreeMap;

#[derive(Clone)]
pub(crate) struct NozzleStatusRecorder {
    nozzle_filament: BTreeMap<i32, i32>,
    extruder_nozzle: BTreeMap<i32, i32>,
    current_extruder_id: i32,
}

impl Default for NozzleStatusRecorder {
    fn default() -> Self {
        Self {
            nozzle_filament: BTreeMap::new(),
            extruder_nozzle: BTreeMap::new(),
            current_extruder_id: -1,
        }
    }
}

impl NozzleStatusRecorder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn is_nozzle_empty(&self, nozzle_id: i32) -> bool {
        !self.nozzle_filament.contains_key(&nozzle_id)
    }

    pub(crate) fn filament_in_nozzle(&self, nozzle_id: i32) -> i32 {
        self.nozzle_filament.get(&nozzle_id).copied().unwrap_or(-1)
    }

    pub(crate) fn nozzle_in_extruder(&self, extruder_id: i32) -> i32 {
        self.extruder_nozzle
            .get(&extruder_id)
            .copied()
            .unwrap_or(-1)
    }

    pub(crate) fn current_extruder_id(&self) -> i32 {
        self.current_extruder_id
    }

    pub(crate) fn set_current_extruder_id(&mut self, id: i32) {
        self.current_extruder_id = id;
    }

    pub(crate) fn set_nozzle_status(&mut self, nozzle_id: i32, filament_id: i32, extruder_id: i32) {
        self.nozzle_filament.insert(nozzle_id, filament_id);
        if extruder_id != -1 {
            self.extruder_nozzle.insert(extruder_id, nozzle_id);
        }
    }

    pub(crate) fn nozzle_filament_map(&self) -> &BTreeMap<i32, i32> {
        &self.nozzle_filament
    }
}
