//! G28 homing expansion (`GCodeProcessor::process_gcode` dispatches G28
//! as a synthetic G1 move over the homed axes).

use super::MotionState;

fn mark_axis(byte: u8, homed: &mut [bool; 3]) {
    let axis = match byte.to_ascii_uppercase() {
        b'X' => 0,
        b'Y' => 1,
        b'Z' => 2,
        _ => return,
    };
    homed[axis] = true;
}

pub(super) fn homed_axes(code: &str) -> [bool; 3] {
    let mut homed = [false; 3];
    let raw = code.split(';').next().unwrap_or_default();
    for word in raw.split_whitespace().skip(1) {
        let compact_axes = !word.is_empty()
            && word
                .bytes()
                .all(|byte| matches!(byte.to_ascii_uppercase(), b'X' | b'Y' | b'Z'));
        if compact_axes {
            for byte in word.bytes() {
                mark_axis(byte, &mut homed);
            }
            continue;
        }
        let bytes = word.as_bytes();
        let numeric_axis_word =
            bytes.len() > 1 && matches!(bytes[1], b'0'..=b'9' | b'+' | b'-' | b'.');
        if !numeric_axis_word {
            continue;
        }
        mark_axis(bytes[0], &mut homed);
    }
    homed
}

pub(super) fn homing_g1(homed: [bool; 3]) -> String {
    let found = homed.into_iter().any(|axis| axis);
    let mut homing = String::from("G1");
    for (axis, homed) in ['X', 'Y', 'Z'].into_iter().zip(homed) {
        if !found || homed {
            homing.push(' ');
            homing.push(axis);
            homing.push('0');
        }
    }
    homing
}

pub(super) fn reset_axis_known(state: &mut MotionState, homed: [bool; 3]) {
    let found = homed.into_iter().any(|axis| axis);
    for (index, homed) in homed.into_iter().enumerate() {
        if !found || homed {
            state.axis_position_known[index] = false;
            state.axis_origin_known[index] = true;
        }
    }
}
