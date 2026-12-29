//! `GCodeProcessor::UsedFilaments::apply_retraction_tracking`
//! (`GCodeProcessor.cpp:2553-2579`, v2.5.5 `767e4008`).

use super::ProcessorConfig;
use crate::WipeTowerType;

pub(super) struct RetractionTracking {
    parking_position: f32,
    extra_loading_move: f32,
    retracted_volume: Vec<f64>,
    recent_toolchange: bool,
}

impl RetractionTracking {
    pub(super) fn from_config(config: &ProcessorConfig<'_>) -> Option<Self> {
        let settings = config.settings;
        let gcode = &settings.printer.gcode;
        let enabled = !config.limits.bbl_printer
            && gcode.single_extruder_multi_material.0
            && settings.filament.gcode.filament_diameter.0.len() > 1
            && settings.process.print.enable_prime_tower.0
            && gcode.wipe_tower_type == WipeTowerType::Type2
            && gcode.enable_filament_ramming.0;
        enabled.then(|| Self {
            parking_position: gcode.parking_pos_retraction.0 as f32,
            extra_loading_move: gcode.extra_loading_move.0 as f32,
            retracted_volume: Vec::new(),
            recent_toolchange: false,
        })
    }

    pub(super) fn on_toolchange(&mut self) {
        self.recent_toolchange = true;
    }

    pub(super) fn apply(&mut self, extruded_volume: f64, filament_id: usize, area: f32) -> f64 {
        let parking_volume = f64::from(area) * f64::from(self.parking_position);
        let extra_loading_volume = f64::from(area) * f64::from(self.extra_loading_move);
        if filament_id >= self.retracted_volume.len() {
            self.retracted_volume
                .resize(filament_id + 1, parking_volume);
        }
        let mut extruded_volume = extruded_volume;
        if self.recent_toolchange {
            extruded_volume -= extra_loading_volume;
            self.recent_toolchange = false;
        }
        self.retracted_volume[filament_id] -= extruded_volume;
        if self.retracted_volume[filament_id] < 0.0 {
            let net_extruded_volume = -self.retracted_volume[filament_id];
            self.retracted_volume[filament_id] = 0.0;
            net_extruded_volume
        } else {
            0.0
        }
    }
}
