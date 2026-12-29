//! Repetier cached speed (`GCodeProcessor.cpp:6983-7024`).
use super::super::motion_util::{command_word, is_command, strtod_word};
use super::MotionState;
use crate::options::GCodeFlavor;

impl MotionState {
    pub(super) fn handle_cached_feedrate(&mut self, code: &str) -> bool {
        if self.gcode_flavor != GCodeFlavor::Repetier {
            return false;
        }
        let command = command_word(code);
        if is_command(command, "M401") {
            self.cached_feedrate = self.feedrate as f32;
        } else if is_command(command, "M402") {
            self.restore_cached_feedrate(code);
        } else {
            return false;
        }
        true
    }

    fn restore_cached_feedrate(&mut self, code: &str) {
        // :7233 uses has_value(char 4), not 'F' (GCodeReader.hpp:35/cpp:316-345).
        // :5384/:5390 only change start; :2888 overwrites it before the next line.
        let feedrate = match strtod_word(code, '\u{4}') {
            Some(value) => value as f32,
            None => self.cached_feedrate,
        };
        if feedrate != f32::MAX {
            self.feedrate = f64::from(feedrate);
        }
    }
}
