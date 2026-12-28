//! Klipper `SAVE_GCODE_STATE` / `RESTORE_GCODE_STATE`
//! (`GCodeProcessor.cpp:4281-4304,6812-6880` v2.5.5).
use super::super::motion_util::{MMMIN_TO_MMSEC, command_word, is_command};
use super::{MotionBlock, MotionState};
use crate::options::GCodeFlavor;
use std::collections::HashMap;

#[derive(Clone)]
pub(in crate::project_slice::gcode_emit::processor) struct KlipperState {
    origin: [f64; 4],
    axis_origin_known: [bool; 3],
    position: [f64; 3],
    axis_position_known: [bool; 3],
    e_position: f64,
    relative: bool,
    e_relative: bool,
    feedrate: f64,
}

pub(in crate::project_slice::gcode_emit::processor) fn klipper_restore_move(
    code: &str,
    states: &States,
) -> bool {
    let command = command_word(code);
    is_command(command, "RESTORE_GCODE_STATE")
        && klipper_param(code, "MOVE", "0") != "0"
        && states.contains_key(&klipper_param(code, "NAME", "default"))
}

/// Value of a Klipper `KEY=value` parameter up to the first `;`, or `fallback`.
fn klipper_param(raw: &str, key: &str, fallback: &str) -> String {
    let command = raw.split(';').next().unwrap_or_default();
    let mut rest = command;
    while let Some(index) = key_boundary(rest, key) {
        let after = rest[index + key.len()..].trim_start();
        if let Some(after) = after.strip_prefix('=') {
            let value = after.trim_start();
            let end = value
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(value.len());
            if end > 0 {
                return value[..end].to_owned();
            }
        }
        rest = &rest[index + key.len()..];
    }
    fallback.to_owned()
}

fn key_boundary(haystack: &str, key: &str) -> Option<usize> {
    (0..=haystack.len().saturating_sub(key.len()))
        .filter(|&index| {
            haystack.is_char_boundary(index) && haystack.is_char_boundary(index + key.len())
        })
        .find(|&index| {
            let boundary = index == 0
                || haystack[..index]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_whitespace());
            boundary
                && haystack
                    .get(index..index + key.len())
                    .is_some_and(|candidate| candidate.eq_ignore_ascii_case(key))
        })
}

impl MotionState {
    pub(in crate::project_slice::gcode_emit::processor) fn klipper_state_command(
        &mut self,
        code: &str,
    ) -> Option<MotionBlock> {
        if self.gcode_flavor != GCodeFlavor::Klipper {
            return None;
        }
        let command = command_word(code);
        if is_command(command, "SAVE_GCODE_STATE") {
            let name = klipper_param(code, "NAME", "default");
            self.klipper_states.insert(
                name,
                KlipperState {
                    origin: self.origin,
                    axis_origin_known: self.axis_origin_known,
                    position: self.position,
                    axis_position_known: self.axis_position_known,
                    e_position: self.e_position,
                    relative: self.relative,
                    e_relative: self.e_relative,
                    feedrate: self.feedrate,
                },
            );
            return None;
        }
        if !is_command(command, "RESTORE_GCODE_STATE") {
            return None;
        }
        let name = klipper_param(code, "NAME", "default");
        let state = self.klipper_states.get(&name).cloned()?;
        self.origin[..3].copy_from_slice(&state.origin[..3]);
        self.axis_origin_known = state.axis_origin_known;
        let move_flag = klipper_param(code, "MOVE", "0") != "0";
        let block = if move_flag {
            let mut speed = state.feedrate;
            if let Ok(value) = klipper_param(code, "MOVE_SPEED", "").parse::<f32>()
                && value.is_finite()
                && value > 0.0
            {
                speed = f64::from(value);
            }
            self.relative = false;
            let old_feedrate = self.feedrate;
            self.feedrate = f64::from(
                ((f64::from(speed as f32) / f64::from(MMMIN_TO_MMSEC)) * f64::from(MMMIN_TO_MMSEC))
                    as f32,
            );
            let start = self.position;
            let target = state.position;
            let delta = [
                target[0] - start[0],
                target[1] - start[1],
                target[2] - start[2],
                0.0,
            ];
            self.position = target;
            let sq_xyz = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]) as f32;
            let e_only = sq_xyz <= 0.0;
            let distance = if e_only {
                0.0
            } else {
                f64::from(sq_xyz.sqrt())
            };
            let block = if distance.is_nan() || distance <= f64::EPSILON {
                None
            } else {
                self.finish_motion_block(distance, delta, 0.0, false)
            };
            self.feedrate = old_feedrate;
            block
        } else {
            None
        };
        self.relative = state.relative;
        self.e_relative = state.e_relative;
        self.feedrate = state.feedrate;
        self.origin[3] = state.origin[3];
        self.e_position = state.e_position;
        if move_flag {
            self.axis_position_known = state.axis_position_known;
        }
        block
    }
}

pub(in crate::project_slice::gcode_emit::processor) type States = HashMap<String, KlipperState>;
