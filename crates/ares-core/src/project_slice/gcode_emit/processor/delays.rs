use super::motion_util::{command_word, is_command, strtod_word};

pub(super) fn command_delay(code: &str) -> Option<f64> {
    let command = command_word(code);
    // GCodeProcessor.cpp:5430–5436: SYNC T synchronizes with additional seconds.
    if is_command(command, "SYNC") {
        return strtod_word(code, 'T');
    }
    // GCodeProcessor.cpp:5347-5355: valid S short-circuits the P lookup.
    if is_command(command, "M400") {
        if let Some(seconds) = strtod_word(code, 'S') {
            return Some(seconds);
        }
        if let Some(milliseconds) = strtod_word(code, 'P') {
            return Some(milliseconds * 0.001);
        }
    }
    // OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:4848-4856. process_G4's
    // `has_value('S') || has_value('P')` short-circuits, so a parseable S
    // suppresses the P lookup; otherwise P counts as milliseconds.
    if is_command(command, "G4") {
        if let Some(seconds) = strtod_word(code, 'S') {
            return Some(seconds);
        }
        if let Some(milliseconds) = strtod_word(code, 'P') {
            return Some(milliseconds * 0.001);
        }
    }
    // GCodeProcessor.cpp:6388-6397; dispatch `:2851` recognizes the exact word `G29`.
    if is_command(command, "G29") {
        return Some(260.0);
    }
    // OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:5150-5157.
    if is_command(command, "M191") && strtod_word(code, 'S').unwrap_or(0.0) > 40.0 {
        return Some(720.0);
    }
    None
}
