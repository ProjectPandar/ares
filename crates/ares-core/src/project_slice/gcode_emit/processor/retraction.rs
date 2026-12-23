//! Effective per-filament firmware-retraction values for `process_G10`/
//! `process_G11` (`GCodeProcessor.cpp:6403-6404,6416-6417`).

use crate::options::GCodeOptions;

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::project_slice::gcode_emit) struct RetractionValues {
    length: Vec<f64>,
    restart_extra: Vec<f64>,
    retraction_speed: Vec<f64>,
    deretraction_speed: Vec<f64>,
}

impl RetractionValues {
    pub(in crate::project_slice::gcode_emit) fn from_gcode(gcode: &GCodeOptions) -> Self {
        Self {
            length: floats(&gcode.retraction_length),
            restart_extra: floats(&gcode.retract_restart_extra),
            retraction_speed: floats(&gcode.retraction_speed),
            deretraction_speed: floats(&gcode.deretraction_speed),
        }
    }

    pub(super) fn from_settings(settings: &crate::ProjectSettings) -> Self {
        let [length, restart_extra, retraction_speed, deretraction_speed] =
            crate::options::project_config_views::effective_retraction(settings);
        Self {
            length: floats(&length),
            restart_extra: floats(&restart_extra),
            retraction_speed: floats(&retraction_speed),
            deretraction_speed: floats(&deretraction_speed),
        }
    }

    pub(super) fn g10(&self, extruder: usize) -> (f64, f64) {
        (
            -at(&self.length, extruder),
            at(&self.retraction_speed, extruder) * 60.0,
        )
    }

    pub(super) fn g11(&self, extruder: usize) -> (f64, f64) {
        (
            at(&self.length, extruder) + at(&self.restart_extra, extruder),
            at(&self.deretraction_speed, extruder) * 60.0,
        )
    }
}

fn floats(values: &crate::OrcaFloats) -> Vec<f64> {
    values.0.iter().map(|value| value.0).collect()
}

fn at(values: &[f64], index: usize) -> f64 {
    values
        .get(index)
        .or_else(|| values.first())
        .copied()
        .unwrap_or(0.0)
}
