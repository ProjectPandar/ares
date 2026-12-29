//! `GCodeProcessor::process_G1` argument admission and linear/arc motion.
use super::{MotionBlock, MotionKind, MotionState, arc, firmware, homing};
use crate::GCodeFlavor;
use crate::project_slice::gcode_emit::processor::motion_util::{
    LinearWords, MMMIN_TO_MMSEC, command_word, is_command, norm, precise_word, scan_linear_code,
    word,
};
use std::f64::consts::PI;

impl MotionState {
    pub(in crate::project_slice::gcode_emit) fn motion(
        &mut self,
        code: &str,
    ) -> Option<MotionBlock> {
        let command = command_word(code);
        if self.gcode_flavor == GCodeFlavor::Klipper
            && (is_command(command, "SAVE_GCODE_STATE")
                || is_command(command, "RESTORE_GCODE_STATE"))
        {
            return self.klipper_state_command(code);
        }
        if is_command(command, "G20") {
            self.units = 25.4;
            return None;
        }
        if is_command(command, "G21") {
            self.units = 1.0;
            return None;
        }
        if is_command(command, "G90") {
            self.relative = false;
            return None;
        }
        if is_command(command, "G91") {
            self.relative = true;
            return None;
        }
        if is_command(command, "M82") {
            self.e_relative = false;
            return None;
        }
        if is_command(command, "M83") {
            self.e_relative = true;
            return None;
        }
        if is_command(command, "G92") {
            self.set_position(code);
            return None;
        }
        if self.handle_config_command(code) || self.handle_cached_feedrate(code) {
            return None;
        }
        if is_command(command, "G10") || is_command(command, "G11") {
            if is_command(command, "G10")
                && self.gcode_flavor == GCodeFlavor::RepRapFirmware
                && firmware::rrf_g10_parameters(code)
            {
                return None;
            }
            // `GCodeProcessor::process_G10/G11` (`GCodeProcessor.cpp:4873-
            // 4893`): emulate a G1 with the retraction E delta and the
            // retraction/deretraction feedrate — the fake G1's line id was
            // already decremented upstream so the M73 cache alignment is
            // unchanged.
            return firmware::emulate_firmware_retraction(self, command);
        }
        if is_command(command, "G28") {
            let homed = super::super::gcode_reader::homed_axes(code);
            self.processing_homing_move = true;
            let block = self.motion(&homing::homing_g1(homed));
            self.processing_homing_move = false;
            homing::reset_axis_known(self, homed);
            return block;
        }
        if is_command(command, "G0") || is_command(command, "G1") {
            let precise = self.gcode_flavor == GCodeFlavor::Klipper;
            let words = scan_linear_code(code, precise);
            return self.linear_motion(words);
        }
        if is_command(command, "M132") {
            reset_m132_origins(&mut self.origin, code);
            return None;
        }
        let is_g2 = is_command(command, "G2");
        if !is_g2 && !is_command(command, "G3") {
            return None;
        }
        if !arc::admits(code) {
            return None;
        }
        if let Some(value) = word(code, 'F') {
            self.feedrate = f64::from(value as f32 * MMMIN_TO_MMSEC);
        }
        let old = self.position;
        let mut next = old;
        // An arc end position is precise_value in every flavor (cpp:6077, :8180).
        // The arc feedrate stays a float (cpp:6154).
        for (axis, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let Some(value) = precise_word(code, letter) else {
                continue;
            };
            let value = value * f64::from(self.units);
            next[axis] = match self.relative {
                true => old[axis] + value,
                false => self.origin[axis] + value,
            };
        }
        let old_e = self.e_position;
        let next_e = match precise_word(code, 'E').map(|value| value * f64::from(self.units)) {
            Some(value) if self.relative || self.e_relative => old_e + value,
            Some(value) => self.origin[3] + value,
            None => old_e,
        };
        let e_delta = next_e - old_e;
        self.e_position = next_e;
        self.position = next;
        let mut delta = [
            next[0] - old[0],
            next[1] - old[1],
            next[2] - old[2],
            e_delta,
        ];
        let xyz_distance = norm([delta[0], delta[1], delta[2], 0.0]);
        let e_only = xyz_distance <= f64::EPSILON;
        let distance;
        {
            let (i, j) = arc::relative_center(
                code,
                [old[0], old[1]],
                [next[0], next[1]],
                is_g2,
                self.units,
            )
            .unwrap_or((0.0, 0.0));
            let center = [old[0] + f64::from(i), old[1] + f64::from(j)];
            let start_radius = [old[0] - center[0], old[1] - center[1]];
            let radius =
                (start_radius[0] * start_radius[0] + start_radius[1] * start_radius[1]).sqrt();
            let same_xy = delta[0].abs() <= f64::EPSILON && delta[1].abs() <= f64::EPSILON;
            let mut sweep = if same_xy {
                0.0
            } else {
                let end_radius = [next[0] - center[0], next[1] - center[1]];
                arc::sweep(start_radius, end_radius, is_g2)
            };
            let turns = word(code, 'P').unwrap_or(0.0);
            let turns = if same_xy && turns == 0.0 { 1.0 } else { turns } * 2.0 * PI;
            sweep += if is_g2 { -turns } else { turns };
            distance = (radius * sweep.abs()).hypot(delta[2]);
            delta[0] = sweep.cos() * radius;
            delta[1] = sweep.sin() * radius;
        }
        self.position = next;
        self.update_position_known_from_axes([
            precise_word(code, 'X').is_some(),
            precise_word(code, 'Y').is_some(),
            precise_word(code, 'Z').is_some(),
        ]);
        self.finish_motion_block(distance, delta, e_delta, e_only)
    }

    #[inline]
    pub(in crate::project_slice::gcode_emit::processor) fn linear_motion(
        &mut self,
        words: LinearWords,
    ) -> Option<MotionBlock> {
        let precise = self.gcode_flavor == GCodeFlavor::Klipper;
        if let Some(value) = words.f {
            self.feedrate = if precise {
                f64::from((value * f64::from(MMMIN_TO_MMSEC)) as f32)
            } else {
                f64::from(value as f32 * MMMIN_TO_MMSEC)
            };
        }
        let old = self.position;
        let mut next = old;
        let units = f64::from(self.units);
        for (axis, word_val) in [words.x, words.y, words.z].into_iter().enumerate() {
            let Some(value) = word_val else {
                continue;
            };
            let value = value * units;
            next[axis] = if self.relative {
                old[axis] + value
            } else {
                self.origin[axis] + value
            };
        }
        let old_e = self.e_position;
        let next_e = match words.e.map(|value| value * units) {
            Some(value) if self.relative || self.e_relative => old_e + value,
            Some(value) => self.origin[3] + value,
            None => old_e,
        };
        let e_delta = next_e - old_e;
        self.e_position = next_e;
        self.position = next;
        self.update_position_known_from_axes([
            words.x.is_some(),
            words.y.is_some(),
            words.z.is_some(),
        ]);
        let delta = [
            next[0] - old[0],
            next[1] - old[1],
            next[2] - old[2],
            e_delta,
        ];
        // `GCodeProcessor.cpp:5287-5295`: `std::max<float>(0.0f, |delta|)` ignores
        // NaN components, so single-axis NaN moves return early before TimeMachine
        // or MoveRecorder.
        let mut max_abs_delta = 0.0_f32;
        for component in delta {
            let abs = (component as f32).abs();
            if abs > max_abs_delta {
                max_abs_delta = abs;
            }
        }
        if max_abs_delta == 0.0 {
            return None;
        }
        let sum_squared = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
        let e_only = if sum_squared == 0.0 {
            true
        } else if sum_squared > 1e-28 {
            false
        } else {
            sum_squared.sqrt() <= f64::EPSILON
        };
        // `move_length` (`GCodeProcessor.cpp:3963-3968`): squared components sum
        // in f64, then narrow to f32 before sqrt.
        let distance = if sum_squared > 0.0 {
            f64::from((sum_squared as f32).sqrt())
        } else {
            f64::from(delta[3].abs() as f32)
        };
        self.finish_motion_block(distance, delta, e_delta, e_only)
    }

    #[inline]
    pub(super) fn finish_motion_block(
        &self,
        distance: f64,
        delta: [f64; 4],
        e_delta: f64,
        e_only: bool,
    ) -> Option<MotionBlock> {
        if distance.is_nan() || distance <= f64::EPSILON {
            return None;
        }
        let has_xy = delta[0] != 0.0 || delta[1] != 0.0;
        let acceleration = if e_only {
            self.retract_acceleration
        } else if self.wiping || (e_delta > 0.0 && has_xy) {
            self.acceleration
        } else {
            self.travel_acceleration
        };
        // The axis factor chain and centripetal limit run in the
        // planner's `prepare` in upstream order
        // (`GCodeProcessor.cpp:3993-4080`); the minimum-rate-selected F travels here.
        Some(MotionBlock {
            klipper: self.klipper,
            junction_deviation: if self.gcode_flavor == GCodeFlavor::MarlinFirmware {
                self.junction_deviation
            } else {
                0.0
            },
            virtual_motion: false,
            distance,
            delta,
            speed: self.block_feedrate(e_delta),
            acceleration,
            centripetal_acceleration: self.acceleration,
            max_feedrate: self.max_feedrate,
            max_acceleration: self.max_acceleration,
            jerk: self.jerk,
            extrude_factor: self.extrude_factor,
            kind: if !self.wiping && e_only && e_delta > 0.0 {
                MotionKind::Unretract
            } else {
                MotionKind::Regular
            },
            e_only,
            smooth_arc: None,
        })
    }
}

fn reset_m132_origins(origin: &mut [f64; 4], code: &str) {
    let trimmed = code.trim_start_matches([' ', '\t']);
    let rest = trimmed.split_once([' ', '\t']).map_or("", |(_, rest)| rest);
    let words = super::super::gcode_reader::parse_axis_words(rest.as_bytes());
    for (letter, axis) in [(b'X', 0), (b'Y', 1), (b'Z', 2), (b'E', 3)] {
        if words.raw_present(letter) {
            origin[axis] = 0.0;
        }
    }
}
