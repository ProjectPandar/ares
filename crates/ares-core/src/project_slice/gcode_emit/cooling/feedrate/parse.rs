use super::super::PART_FAN_MARKER;
use super::super::role_fans::{find_marker_start, is_native_fan_marker};
use super::{
    Adjustment, CoolingLine, State, TYPE_ADJUSTABLE, TYPE_EXTERNAL_PERIMETER, TYPE_EXTRUDE_END,
    TYPE_FAN_MARKER, TYPE_G0, TYPE_G1, TYPE_G2, TYPE_G3, TYPE_G4, TYPE_G92, TYPE_HAS_F,
    TYPE_SET_TOOL, TYPE_WIPE,
};

const SET_SPEED: &[u8] = b";_EXTRUDE_SET_SPEED";
const EXTERNAL_PERIMETER: &[u8] = b";_EXTERNAL_PERIMETER";
const WIPE: &[u8] = b";_WIPE";

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit::cooling) struct ParseSummary {
    pub(in crate::project_slice::gcode_emit::cooling) end_tool: usize,
    pub(in crate::project_slice::gcode_emit::cooling) has_mid_layer_toolchange: bool,
    pub(in crate::project_slice::gcode_emit::cooling) has_extra_fan_markers: bool,
}

pub(super) fn layer(gcode: &[u8], state: &mut State) -> ParseSummary {
    for adjustment in &mut state.adjustments {
        adjustment.reset();
    }
    let mut current_tool = state.current_tool;
    let mut has_mid_layer_toolchange = false;
    let mut has_extra_fan_markers = false;
    let mut active_speed_modifier = None;
    let mut layer_had_extrusion = false;
    let mut start = 0;

    while start < gcode.len() {
        let kind = command_type(&gcode[start..]);
        if kind != 0 {
            let mut new_position = state.position;
            let mut line_kind = kind;
            let (end, comment_start, comment_has_underscore) = parse_position_line(
                gcode,
                start,
                state.position,
                &mut new_position,
                &mut line_kind,
            );
            let mut line = CoolingLine::new(line_kind, start, end);
            let index = state.tool_map[current_tool];
            let config = state.adjustments[index].config;

            let (has_fan, external_perimeter, wipe, set_speed) = match comment_start {
                Some(c_abs) if comment_has_underscore => classify_motion_comment(gcode, c_abs, end),
                _ => (false, false, false, false),
            };
            has_extra_fan_markers |= has_fan;
            if external_perimeter {
                line.kind |= TYPE_EXTERNAL_PERIMETER;
            }
            if wipe {
                line.kind |= TYPE_WIPE;
            }

            if set_speed {
                layer_had_extrusion = true;
            }
            if set_speed && !wipe && !(config.keep_outer_wall_speed && external_perimeter) {
                line.kind |= TYPE_ADJUSTABLE;
                active_speed_modifier = Some(state.adjustments[index].lines.len());
            }

            measure_and_aggregate(
                &mut line,
                &mut state.position,
                new_position,
                active_speed_modifier,
                &mut state.adjustments[index],
            );
            state.position = new_position;
            if !layer_had_extrusion {
                line.time = 0.0;
                line.maximum_time = 0.0;
            }
            if line.kind != 0 {
                state.adjustments[index].lines.push(line);
            }
            start = end;
            continue;
        }

        let end = crate::project_slice::gcode_emit::emit_helpers::find_byte(&gcode[start..], b'\n')
            .map_or(gcode.len(), |offset| start + offset + 1);
        let raw_line = &gcode[start..end];
        if !(start == 0 && raw_line == PART_FAN_MARKER) && find_marker_start(raw_line).is_some() {
            has_extra_fan_markers = true;
        }
        let mut text = raw_line;
        if text.ends_with(b"\n") {
            text = &text[..text.len() - 1];
        }
        if text.ends_with(b"\r") {
            text = &text[..text.len() - 1];
        }

        let mut line = CoolingLine::new(0, start, end);
        if text.starts_with(b";_EXTRUDE_END") {
            line.kind = TYPE_EXTRUDE_END;
            active_speed_modifier = None;
        } else if let Some(tool) = tool_id(text, state.toolchange_prefix.as_bytes()) {
            if tool < state.tool_map.len() && tool != current_tool {
                line.kind = TYPE_SET_TOOL;
                current_tool = tool;
                has_mid_layer_toolchange = true;
            }
        } else if text.starts_with(b"G4 ") {
            line.kind = TYPE_G4;
            // `CoolingBuffer.cpp:562-566`: `find('S', 3)` returns npos when S
            // is absent, and `npos > 0` selects the first branch, so P-only
            // waits parse from the beginning (`atof("G4 P100") == 0`).
            line.time = text
                .iter()
                .skip(3)
                .position(|byte| *byte == b'S')
                .and_then(|offset| std::str::from_utf8(&text[3 + offset + 1..]).ok())
                .map(crate::project::atof_decimal_point)
                .unwrap_or(0.0) as f32;
            line.maximum_time = line.time;
        } else if is_native_fan_marker(raw_line) {
            // CoolingBuffer.cpp:547-577 stores the marker lines too; they take
            // part in the unstable sort and thereby in the float summation order.
            line.kind = TYPE_FAN_MARKER;
        }

        if !layer_had_extrusion {
            line.time = 0.0;
            line.maximum_time = 0.0;
        }
        if line.kind != 0 {
            state.adjustments[state.tool_map[current_tool]]
                .lines
                .push(line);
        }
        start = end;
    }

    ParseSummary {
        end_tool: current_tool,
        has_mid_layer_toolchange,
        has_extra_fan_markers,
    }
}

fn classify_motion_comment(gcode: &[u8], c_abs: usize, end: usize) -> (bool, bool, bool, bool) {
    let mut text_end = end;
    if text_end > c_abs && gcode[text_end - 1] == b'\n' {
        text_end -= 1;
    }
    if text_end > c_abs && gcode[text_end - 1] == b'\r' {
        text_end -= 1;
    }
    let comment = &gcode[c_abs..text_end];
    (
        find_marker_start(&gcode[c_abs..end]).is_some(),
        contains(comment, EXTERNAL_PERIMETER),
        contains(comment, WIPE),
        contains(comment, SET_SPEED),
    )
}

fn tool_id(line: &[u8], prefix: &[u8]) -> Option<usize> {
    let suffix = line.strip_prefix(prefix)?;
    let length = suffix
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    (length > 0).then(|| {
        std::str::from_utf8(&suffix[..length])
            .unwrap()
            .parse::<u32>()
            .unwrap_or(0) as usize
    })
}

#[inline(always)]
fn command_type(line: &[u8]) -> u32 {
    if line.len() < 3 || line[0] != b'G' {
        return 0;
    }
    match (line[1], line[2]) {
        (b'1', b' ') => TYPE_G1,
        (b'0', b' ') => TYPE_G0,
        (b'2', b' ') => TYPE_G2,
        (b'3', b' ') => TYPE_G3,
        (b'9', b'2') if line.get(3) == Some(&b' ') => TYPE_G92,
        _ => 0,
    }
}

/// Single-pass scanner for a `G0`/`G1`/`G2`/`G3`/`G92` line starting at `start`
/// in `gcode`. Mirrors `CoolingBuffer.cpp:395-436`: the parser only breaks on
/// `;` at the start of a word; a semicolon attached to a value is consumed by
/// the word skipper, so words after spaces inside a comment are still parsed
/// (e.g. `F` from `; Filament gcode` sets feedrate 0).
#[inline]
fn parse_position_line(
    gcode: &[u8],
    start: usize,
    current_position: [f32; 7],
    position: &mut [f32; 7],
    kind: &mut u32,
) -> (usize, Option<usize>, bool) {
    let len = gcode.len();
    let mut content_end = (start + 3).min(len);
    while content_end < len && gcode[content_end] != b'\n' {
        content_end += 1;
    }
    let end = if content_end < len {
        content_end + 1
    } else {
        content_end
    };
    let comment_start = gcode[start..content_end]
        .iter()
        .position(|byte| *byte == b';')
        .map(|offset| start + offset);
    let comment_has_underscore =
        comment_start.is_some_and(|comment| gcode[comment..content_end].contains(&b'_'));
    let mut i = (start + 3).min(content_end);
    while i < content_end {
        while i < content_end && (gcode[i] == b' ' || gcode[i] == b'\t') {
            i += 1;
        }
        if i >= content_end || gcode[i] == b';' {
            break;
        }
        let axis = gcode[i];
        let value_start = i + 1;
        let mut word_end = value_start;
        while word_end < content_end && gcode[word_end] != b' ' && gcode[word_end] != b'\t' {
            word_end += 1;
        }
        if matches!(axis, b'X' | b'Y' | b'Z' | b'E' | b'F' | b'I' | b'J') {
            let value = parse_atof_prefix(&gcode[value_start..content_end]) as f32;
            match axis {
                b'X' => position[0] = value,
                b'Y' => position[1] = value,
                b'Z' => position[2] = value,
                b'E' => position[3] = value,
                b'F' => {
                    // `CoolingBuffer.cpp:408-412`: `new_pos[4] = float(atof(...));
                    // ... new_pos[4] /= 60.f;` — single-precision divide.
                    position[4] = value / 60.0_f32;
                    *kind |= TYPE_HAS_F * u32::from(*kind & TYPE_G92 == 0);
                }
                b'I' => position[5] = value + current_position[0],
                _ => position[6] = value + current_position[1],
            }
        }
        i = word_end;
    }
    (end, comment_start, comment_has_underscore)
}

/// `atof_decimal_point` (`LocalesUtils.cpp:95-106`) over the remainder of the
/// source line: skip leading whitespace and one `+`, returning 0 for `+-`.
fn parse_atof_prefix(bytes: &[u8]) -> f64 {
    let mut index = 0;
    while index < bytes.len() && (bytes[index] == b' ' || (b'\t'..=b'\r').contains(&bytes[index])) {
        index += 1;
    }
    if bytes.get(index) == Some(&b'+') {
        index += 1;
        if bytes.get(index) == Some(&b'-') {
            return 0.0;
        }
    }
    crate::project::parse_decimal_prefix_bytes(&bytes[index..]).0
}

fn measure_and_aggregate(
    line: &mut CoolingLine,
    state_position: &mut [f32; 7],
    new_position: [f32; 7],
    active_speed_modifier: Option<usize>,
    adjustment: &mut Adjustment,
) {
    let config = adjustment.config;
    let lines = &mut adjustment.lines;
    if line.kind & TYPE_G92 != 0 {
        return;
    }
    if config.relative_e {
        state_position[3] = 0.0;
    }
    let adjustable_block = line.kind & TYPE_ADJUSTABLE != 0 || active_speed_modifier.is_some();
    measure_movement(
        line,
        state_position,
        new_position,
        config.minimum_speed,
        adjustable_block,
    );

    let Some(index) = active_speed_modifier else {
        return;
    };
    if index >= lines.len() || line.kind & (TYPE_G1 | TYPE_G2 | TYPE_G3) == 0 {
        return;
    }
    let speed_modifier = &mut lines[index];
    speed_modifier.length += line.length;
    speed_modifier.time += line.time;
    if speed_modifier.maximum_time != f32::MAX {
        if line.maximum_time == f32::MAX {
            speed_modifier.maximum_time = f32::MAX;
        } else {
            speed_modifier.maximum_time += line.maximum_time;
        }
    }
    line.kind = 0;
}

fn measure_movement(
    line: &mut CoolingLine,
    current_position: &[f32; 7],
    new_position: [f32; 7],
    minimum_speed: f32,
    adjustable_block: bool,
) {
    if line.kind & TYPE_G92 != 0 {
        return;
    }
    let dx = new_position[0] - current_position[0];
    let dy = new_position[1] - current_position[1];
    let dz = new_position[2] - current_position[2];
    let xy_squared = if line.kind & (TYPE_G2 | TYPE_G3) != 0 {
        let length = arc_length(
            [current_position[0], current_position[1]],
            [new_position[0], new_position[1]],
            [new_position[5], new_position[6]],
            line.kind & TYPE_G3 != 0,
        );
        length * length
    } else {
        dx * dx + dy * dy
    };
    let distance_squared = xy_squared + dz * dz;
    if distance_squared > 0.0 {
        line.length = distance_squared.sqrt();
    } else if (new_position[3] - current_position[3]).abs() > 0.0 {
        line.length = (new_position[3] - current_position[3]).abs();
    }

    line.feedrate = new_position[4];
    if line.length > 0.0 {
        line.time = line.length / line.feedrate;
    }
    line.maximum_time = line.time;
    if adjustable_block {
        line.maximum_time = if minimum_speed == 0.0 {
            f32::MAX
        } else {
            line.time.max(line.length / minimum_speed)
        };
    }
}

fn arc_length(start: [f32; 2], end: [f32; 2], center: [f32; 2], ccw: bool) -> f32 {
    let first = [center[0] - start[0], center[1] - start[1]];
    let second = [center[0] - end[0], center[1] - end[1]];
    let radius = (first[0] * first[0] + first[1] * first[1]).sqrt();
    let difference = [first[0] - second[0], first[1] - second[1]];
    let radians = if (difference[0] * difference[0] + difference[1] * difference[1]).sqrt() < 1e-6 {
        std::f64::consts::TAU as f32
    } else {
        let dot = first[0] * second[0] + first[1] * second[1];
        let cross =
            f64::from(first[0]) * f64::from(second[1]) - f64::from(first[1]) * f64::from(second[0]);
        let radians = cross.atan2(f64::from(dot)) as f32;
        if ccw {
            if radians < 0.0 {
                (std::f64::consts::TAU + f64::from(radians)) as f32
            } else {
                radians
            }
        } else if radians < 0.0 {
            radians.abs()
        } else {
            (std::f64::consts::TAU - f64::from(radians)) as f32
        }
    };
    radius * radians
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}
