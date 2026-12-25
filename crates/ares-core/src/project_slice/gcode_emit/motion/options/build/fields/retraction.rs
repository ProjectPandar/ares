//! Selected-filament getters (`Extruder.cpp:172–235`, GCode FILAMENT_CONFIG).

use super::super::super::MotionOptions;
use super::super::context::Prelude;
use crate::{OrcaFloats, ProjectSettings};

fn at<T>(values: &[T], index: usize) -> Option<&T> {
    values.get(index).or_else(|| values.first())
}

fn float(values: &OrcaFloats, index: usize) -> f64 {
    at(&values.0, index).map_or(0.0, |value| value.0)
}

pub(super) fn apply(options: &mut MotionOptions, prelude: &Prelude<'_>, runtime: &ProjectSettings) {
    let Prelude {
        gcode,
        heads,
        retraction_speed,
        deretraction_speed,
        ..
    } = prelude;
    let fi = heads.filament;
    let ext = heads.extruder;
    options.retraction_length = float(&gcode.retraction_length, ext);
    options.retract_length_toolchange = float(&gcode.retract_length_toolchange, ext);
    options.retract_restart_extra_toolchange = float(&gcode.retract_restart_extra_toolchange, ext);
    options.retract_restart_extra = float(&gcode.retract_restart_extra, ext);
    options.deretraction_feedrate = deretraction_speed * 60.0;
    options.retraction_feedrate = retraction_speed * 60.0;
    // Wipe::calculateWipeRetractionLengths reads config_index() (GCode.cpp:578,584).
    options.retraction_during_wipe_speed = float(&gcode.retraction_speed, ext);
    options.z_hop = float(&gcode.z_hop, ext);
    options.retract_lift_above = float(&gcode.retract_lift_above, ext);
    options.retract_lift_below = float(&gcode.retract_lift_below, ext);
    options.retract_lift_enforce = at(&gcode.retract_lift_enforce.0, fi)
        .copied()
        .unwrap_or_default();
    options.z_hop_type = at(&gcode.z_hop_types.0, fi).copied().unwrap_or_default();
    // Extruder::travel_slope alone uses physical extruder_id(), not m_id.
    options.travel_slope_radians =
        float(&gcode.travel_slope, heads.live) * std::f64::consts::PI / 180.0;
    // The runtime view has the overrides and the filament map applied (Print.cpp:4730-4749).
    let print = &runtime.project.print;
    options.wipe = at(&print.wipe.0, fi).is_some_and(|value| value.0);
    options.wipe_distance = float(&print.wipe_distance, fi);
    options.wipe_retraction_distance = float(&print.wipe_distance, ext);
    options.retraction_minimum_travel = float(&print.retraction_minimum_travel, fi);
    options.short_travel_distance = float(&print.retraction_minimum_travel, fi);
    options.retract_when_changing_layer =
        at(&print.retract_when_changing_layer.0, fi).is_some_and(|value| value.0);
}
