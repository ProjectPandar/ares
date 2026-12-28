//! `GCodeProcessor` axis limits, junction deviation and logical position.

use super::super::motion_util::{MMMIN_TO_MMSEC, has_unknown_axis};
use super::super::slot_limits::SlotMachineLimits;
use super::{GCodeFlavor, MotionState, word};

impl MotionState {
    pub(in crate::project_slice::gcode_emit::processor) fn with_slot_limits(
        limits: crate::project_slice::gcode_emit::processor::ProcessorLimits,
        slot_limits: SlotMachineLimits,
        retraction: super::super::RetractionValues,
    ) -> Self {
        let travel = if limits.gcode_flavor.supports_separate_travel_acceleration() {
            limits.travel_acceleration
        } else {
            0.0
        };
        let max_feedrate = slot_limits.active_feedrate();
        let max_acceleration = slot_limits.active_acceleration();
        Self {
            gcode_flavor: limits.gcode_flavor,
            bbl_printer: limits.bbl_printer,
            junction_deviation: limits.junction_deviation,
            min_extruding_rate: limits.min_extruding_rate,
            min_travel_rate: limits.min_travel_rate,
            max_feedrate,
            max_acceleration,
            slot_limits,
            jerk: limits.jerk,
            retraction,
            ..Self::with_acceleration_limits(
                limits.print_acceleration,
                limits.retract_acceleration,
                travel,
            )
        }
    }

    pub(in crate::project_slice::gcode_emit::processor) fn set_machine_config_idx(
        &mut self,
        slot: usize,
    ) {
        self.slot_limits.set_active_slot(slot);
        self.max_feedrate = self.slot_limits.active_feedrate();
        self.max_acceleration = self.slot_limits.active_acceleration();
    }

    pub(in crate::project_slice::gcode_emit::processor) fn slot0_max_acceleration(
        &self,
    ) -> [f32; 4] {
        self.slot_limits.slot0_acceleration()
    }

    /// `GCodeProcessor.cpp:3987–3989,4347–4349,5726–5740`: zero E delta
    /// selects the travel floor; retracts and E-only moves use extrusion.
    #[inline]
    pub(super) fn block_feedrate(&self, e_delta: f64) -> f64 {
        self.feedrate.max(if e_delta == 0.0 {
            self.min_travel_rate
        } else {
            self.min_extruding_rate
        })
    }

    /// `GCodeProcessor.cpp:5160-5201` (M201) and `:5179-5201` (M203):
    /// acceleration values apply raw; feedrate values apply raw only for
    /// Marlin/Smoothie/Klipper and are converted from mm/min otherwise
    /// (M203 is ignored entirely for Repetier).
    pub(super) fn update_axis_limits(&mut self, code: &str, acceleration: bool) {
        if !acceleration && self.gcode_flavor == GCodeFlavor::Repetier {
            return;
        }
        let factor = if acceleration {
            if self.units == 25.4
                && !matches!(
                    self.gcode_flavor,
                    GCodeFlavor::RepRapSprinter | GCodeFlavor::RepRapFirmware
                )
            {
                25.4
            } else {
                1.0
            }
        } else if matches!(
            self.gcode_flavor,
            GCodeFlavor::MarlinLegacy
                | GCodeFlavor::MarlinFirmware
                | GCodeFlavor::Klipper
                | GCodeFlavor::Smoothie
        ) {
            1.0
        } else {
            MMMIN_TO_MMSEC
        };
        for (axis, letter) in ['X', 'Y', 'Z', 'E'].into_iter().enumerate() {
            if let Some(value) = word(code, letter) {
                let scaled = (value as f32 * factor) as f64;
                self.slot_limits.set_all_slots(acceleration, axis, scaled);
            }
        }
        if acceleration {
            self.max_acceleration = self.slot_limits.active_acceleration();
        } else {
            self.max_feedrate = self.slot_limits.active_feedrate();
        }
    }

    /// `GCodeProcessor.cpp:5400-5418`: M566 jerk limits are always
    /// specified in mm/min and converted to mm/s.
    pub(super) fn update_jerk_limits(&mut self, code: &str) {
        for (axis, letter) in ['X', 'Y', 'Z', 'E'].into_iter().enumerate() {
            self.jerk[axis] = word(code, letter).map_or(self.jerk[axis], |value| {
                (value as f32 * MMMIN_TO_MMSEC) as f64
            });
        }
    }

    pub(in crate::project_slice::gcode_emit::processor) fn update_position_known_from_axes(
        &mut self,
        axes: [bool; 3],
    ) {
        if self.relative || self.processing_homing_move {
            return;
        }
        for (axis, present) in axes.into_iter().enumerate() {
            if present {
                self.axis_position_known[axis] = self.axis_origin_known[axis];
            }
        }
    }

    pub(super) fn set_position(&mut self, code: &str) {
        let e = word(code, 'E');
        let position = ['X', 'Y', 'Z'].map(|letter| word(code, letter));
        if e.is_none() && position.iter().all(Option::is_none) && !has_unknown_axis(code) {
            self.origin = [
                self.position[0],
                self.position[1],
                self.position[2],
                self.e_position,
            ];
            self.axis_origin_known = self.axis_position_known;
            return;
        }
        if let Some(value) = e {
            self.e_position = f64::from(value as f32 * self.units);
        }
        for (axis, value) in position.into_iter().enumerate() {
            if let Some(value) = value {
                self.origin[axis] = self.position[axis] - f64::from(value as f32 * self.units);
                self.axis_origin_known[axis] = self.axis_position_known[axis];
            }
        }
    }
}
