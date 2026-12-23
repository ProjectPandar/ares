//! Toolchange position capture/synchronization
//! (`GCode.cpp:161-202,8397-8428`, `GCode.hpp:868-877`).

use super::EmitState;
use crate::project_slice::gcode_emit::processor::gcode_reader::parse_axis_words;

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
        let words = parse_axis_words(&raw[command_end..]);
        match command {
            b"G90" => absolute = true,
            b"G91" => absolute = false,
            b"G0" | b"G1" | b"G2" | b"G3" => {
                if let Some(x) = words.value(b'X') {
                    let x = f64::from(x as f32);
                    position.0 = resolve_coordinate(position.0, x, absolute);
                }
                if let Some(y) = words.value(b'Y') {
                    let y = f64::from(y as f32);
                    position.1 = resolve_coordinate(position.1, y, absolute);
                }
            }
            b"G92" => {
                if words.has(b'X') || words.has(b'Y') {
                    frame_known = false;
                }
            }
            b"G28" => {
                let homes_all = !words.has(b'X') && !words.has(b'Y') && !words.has(b'Z');
                if homes_all || words.has(b'X') || words.has(b'Y') {
                    frame_known = false;
                }
            }
            _ => {}
        }
    }
    frame_known.then_some(position)
}
