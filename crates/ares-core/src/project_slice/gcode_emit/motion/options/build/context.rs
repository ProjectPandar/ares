//! `from_traversal` prelude — the `let`-bindings that resolve the config views
//! and speeds used by the `MotionOptions` struct literal. Split from `build.rs`
//! for the <400 LOC rule; destructured back into identically-named locals so the
//! field expressions stay verbatim.

use super::retraction;
use crate::options::{GCodeOptions, ProjectSettings};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

/// The resolved inputs the `MotionOptions` field expressions draw from.
pub(super) struct Prelude<'a> {
    pub full: &'a ProjectSettings,
    pub gcode: &'a GCodeOptions,
    pub filament: usize,
    pub physical: usize,
    pub nozzle_index: usize,
    pub filament_diameter: f64,
    pub travel_speed: f64,
    pub wipe_travel_speed: f64,
    pub retraction_speed: f64,
    pub deretraction_speed: f64,
}

pub(super) fn prelude(traversal: &PreparedPostClassicTraversal, filament: usize) -> Prelude<'_> {
    let full = &traversal.resolved.views.full;
    let gcode = &traversal.resolved.views.runtime_gcode;
    let filament_diameter = gcode
        .filament_diameter
        .0
        .get(filament)
        .or_else(|| gcode.filament_diameter.0.first())
        .map_or(1.75, |value| value.0);
    let physical_index = crate::options::mapped_extruder_id(full, filament);
    let nozzle_index = traversal.resolved.nozzle_config_index(filament);
    let travel_speed = gcode.travel_speed.get_at(physical_index);
    let wipe_travel_speed = gcode.travel_speed.get_at(nozzle_index);
    let (retraction_speed, deretraction_speed) = retraction::speeds(gcode, filament);
    Prelude {
        full,
        gcode,
        filament,
        physical: gcode
            .filament_map
            .0
            .get(filament)
            .map_or(0, |value| (value.0 - 1) as usize),
        filament_diameter,
        nozzle_index,
        travel_speed,
        wipe_travel_speed,
        retraction_speed,
        deretraction_speed,
    }
}
