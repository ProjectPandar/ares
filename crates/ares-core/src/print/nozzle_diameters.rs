//! `nozzle_diameter_for_filament` (`PrintConfig.cpp:148-155`).

use crate::{OrcaFloats, OrcaInts};

/// `Print` rewrites its `filament_map` when filament grouping ends, so the caller chooses the map
/// that upstream holds at the ported step.
#[derive(Clone, Copy)]
pub(crate) struct NozzleDiameters<'a> {
    pub(crate) by_extruder: &'a OrcaFloats,
    pub(crate) filament_map: &'a OrcaInts,
    pub(crate) is_bbl: bool,
}

impl NozzleDiameters<'_> {
    /// On a Bambu Lab printer with several nozzles, the one-based filament goes through the map;
    /// `get_at` falls back to the first nozzle past the list.
    pub(crate) fn for_filament(self, filament_id: i32) -> f64 {
        let nozzles = &self.by_extruder.0;
        let extruder = usize::try_from(filament_id - 1)
            .ok()
            .filter(|_| self.is_bbl && nozzles.len() > 1)
            .and_then(|index| self.filament_map.0.get(index))
            .map_or(filament_id, |extruder| extruder.0);
        usize::try_from(extruder - 1)
            .ok()
            .and_then(|index| nozzles.get(index))
            .unwrap_or(&nozzles[0])
            .0
    }
}
