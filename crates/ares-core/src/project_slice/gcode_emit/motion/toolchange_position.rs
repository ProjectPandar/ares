//! Toolchange position capture/synchronization
//! (`GCode.cpp:161-202,8397-8428`, `GCode.hpp:868-877`).

use super::EmitState;

pub(in crate::project_slice::gcode_emit) struct ToolchangePositionState {
    emitted_xy: (f64, f64),
}

/// `GCode::capture_toolchange_position` (`GCode.cpp:8397-8406`).
pub(in crate::project_slice::gcode_emit) fn capture_toolchange_position(
    state: &EmitState,
) -> Option<ToolchangePositionState> {
    if state.exclusion_volumes.is_none() || !state.last_position_defined || !state.extruder_selected
    {
        return None;
    }
    let [offset_x, offset_y] = state.xy_offset_f32();
    let x = state.last_scaled_position.0 as f64 * state.scale_factor + state.origin.0
        - state.extruder_offset.0;
    let y = state.last_scaled_position.1 as f64 * state.scale_factor + state.origin.1
        - state.extruder_offset.1;
    Some(ToolchangePositionState {
        emitted_xy: (x - f64::from(offset_x), y - f64::from(offset_y)),
    })
}

/// `GCode::synchronize_toolchange_position` (`GCode.cpp:8408-8429`).
pub(in crate::project_slice::gcode_emit) fn synchronize_toolchange_position(
    state: &mut EmitState,
    before: &ToolchangePositionState,
    emitted_gcode: &[u8],
) {
    if !state.extruder_selected {
        return;
    }
    let Some(emitted_xy) = emitted_xy_after_gcode(emitted_gcode, before.emitted_xy) else {
        return;
    };
    let [offset_x, offset_y] = state.xy_offset_f32();
    let writer_x = emitted_xy.0 + f64::from(offset_x);
    let writer_y = emitted_xy.1 + f64::from(offset_y);
    state.x = writer_x;
    state.y = writer_y;
    let defined = state.last_position_defined;
    let point_x =
        ((writer_x - state.origin.0 + state.extruder_offset.0) / state.scale_factor) as i64;
    let point_y =
        ((writer_y - state.origin.1 + state.extruder_offset.1) / state.scale_factor) as i64;
    state.last_scaled_position = (point_x, point_y);
    state.last_position_defined = defined;
    state.pending_start_position = None;
}

fn resolve_coordinate(current: f64, value: f64, absolute: bool) -> f64 {
    if absolute { value } else { current + value }
}

/// `emitted_xy_after_gcode` (`GCode.cpp:161-202`): follow standard
/// motion/modal commands and reject invented coordinates after G92/G28.
fn emitted_xy_after_gcode(gcode: &[u8], initial_xy: (f64, f64)) -> Option<(f64, f64)> {
    let mut position = initial_xy;
    let mut absolute = true;
    let mut frame_known = true;
    for raw in gcode.split(|&byte| byte == b'\n' || byte == b'\r') {
        let raw = raw.split(|&byte| byte == b';').next().unwrap_or_default();
        let start = raw
            .iter()
            .position(|&byte| !matches!(byte, b' ' | b'\t'))
            .unwrap_or(raw.len());
        let command_end = raw[start..]
            .iter()
            .position(|&byte| matches!(byte, b' ' | b'\t'))
            .map_or(raw.len(), |offset| start + offset);
        let command = &raw[start..command_end];
        let words = scan_words(&raw[command_end..]);
        match command {
            b"G90" => absolute = true,
            b"G91" => absolute = false,
            b"G0" | b"G1" | b"G2" | b"G3" => {
                if let Some(x) = words.x {
                    let x = f64::from(x as f32);
                    position.0 = resolve_coordinate(position.0, x, absolute);
                }
                if let Some(y) = words.y {
                    let y = f64::from(y as f32);
                    position.1 = resolve_coordinate(position.1, y, absolute);
                }
            }
            b"G92" => {
                if words.x.is_some() || words.y.is_some() {
                    frame_known = false;
                }
            }
            b"G28" => {
                let homes_all = words.x.is_none() && words.y.is_none() && words.z.is_none();
                if homes_all || words.x.is_some() || words.y.is_some() {
                    frame_known = false;
                }
            }
            _ => {}
        }
    }
    frame_known.then_some(position)
}

#[derive(Default)]
struct Words {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
}

fn scan_words(rest: &[u8]) -> Words {
    let mut words = Words::default();
    let mut index = 0;
    while index < rest.len() {
        if matches!(rest[index], b' ' | b'\t') {
            index += 1;
            continue;
        }
        let letter = rest[index];
        let start = index + 1;
        let Some(end) = number_end(rest, start).filter(|&end| end_of_word(rest.get(end))) else {
            index = skip_word(rest, index + 1);
            continue;
        };
        let value = std::str::from_utf8(&rest[start..end])
            .ok()
            .and_then(|text| text.parse::<f64>().ok());
        if let Some(value) = value {
            match letter {
                b'X' => words.x = Some(value),
                b'Y' => words.y = Some(value),
                b'Z' => words.z = Some(value),
                _ => {}
            }
        }
        index = end;
    }
    words
}

fn skip_word(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && !matches!(bytes[index], b' ' | b'\t' | b'\0') {
        index += 1;
    }
    index
}

fn end_of_word(byte: Option<&u8>) -> bool {
    byte.is_none_or(|&byte| matches!(byte, b' ' | b'\t' | b'\0'))
}

fn number_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    if index < bytes.len() && bytes[index] == b'-' {
        index += 1;
    }
    let mut digits = false;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
        digits = true;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            digits = true;
        }
    }
    if !digits {
        return None;
    }
    if index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
        let mut exponent = index + 1;
        if exponent < bytes.len() && matches!(bytes[exponent], b'+' | b'-') {
            exponent += 1;
        }
        let digits_start = exponent;
        while exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
            exponent += 1;
        }
        if exponent > digits_start {
            index = exponent;
        }
    }
    Some(index)
}
