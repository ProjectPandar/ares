//! FanMover text helpers — fan command formatting, word parsing, motion
//! parsing, line splitting/rewriting, and the role tag mapping
//! (`FanMover.cpp` mirrors).

use crate::{ExtrusionRole, GCodeFlavor};

use super::BufferData;

/// The position/speed state FanMover needs to track per line — filled by
/// the caller's line walk (upstream reads these off the GCodeReader).
#[derive(Clone, Copy, Default)]
pub(super) struct LineMotion {
    pub(super) has_f: bool,
    pub(super) f_mm_s: f32,
    pub(super) dist: f32,
    pub(super) x: Option<f32>,
    pub(super) y: Option<f32>,
    pub(super) z: Option<f32>,
    pub(super) e: Option<f32>,
    pub(super) dx: f32,
    pub(super) dy: f32,
    pub(super) dz: f32,
    pub(super) de: f32,
}

pub(super) fn set_fan_line(
    percent: i16,
    gcode_comments: bool,
    part_cooling_fan_min_pwm: i32,
) -> String {
    // `GCodeWriter::set_fan` (GCodeWriter.cpp:1114) terminates the command
    // with a newline; a buffered kickstart line then flushes as `raw + "\n"`
    // leaving a blank line after the command, matching upstream.
    let mut percent = percent;
    if percent > 0 && part_cooling_fan_min_pwm > 0 && i32::from(percent) < part_cooling_fan_min_pwm
    {
        percent = part_cooling_fan_min_pwm.min(i32::from(i16::MAX)) as i16;
    }
    let comment = match (gcode_comments, percent == 0) {
        (true, true) => " ; disable fan",
        (true, false) => " ; enable fan",
        (false, _) => "",
    };
    format!("M106 S{}{comment}\n", fan_pwm(percent))
}

pub(super) fn fan_pwm(percent: i16) -> u32 {
    (255.5 * f32::from(percent) / 100.0) as u32
}

pub(super) fn read_fan_speed(code: &str, flavor: GCodeFlavor) -> i16 {
    if code.starts_with("M106") {
        let p = word(code, 'P');
        if let Some(p) = p
            && flavor != GCodeFlavor::Mach3
            && flavor != GCodeFlavor::Machinekit
            && p != 1.0
        {
            return -1;
        }
        word(code, 'S').map_or(-1, |speed| speed as i16)
    } else if code.starts_with("M127") || code.starts_with("M107") {
        0
    } else if code.starts_with("M126")
        && (flavor == GCodeFlavor::MakerWare || flavor == GCodeFlavor::Sailfish)
    {
        word(code, 'T').map_or(-1, |speed| speed as i16)
    } else {
        -1
    }
}

pub(super) fn fan_percent(speed: i16) -> i16 {
    (100.0 * f64::from(speed) / 255.0) as i16
}

/// `get_axis_value` (`FanMover.cpp:72-94`): find the first `" <axis>"`
/// pair in the raw line and parse a `strtod` numeric prefix.
pub(super) fn word(code: &str, letter: char) -> Option<f32> {
    let bytes = code.as_bytes();
    let letter = letter as u8;
    let pos = bytes
        .windows(2)
        .position(|pair| pair[0] == b' ' && pair[1] == letter)?
        + 2;
    Some(parse_numeric_prefix(&code[pos..]))
}

fn parse_numeric_prefix(text: &str) -> f32 {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let start = index;
    if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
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
        return 0.0;
    }
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        let mut exponent = index + 1;
        if exponent < bytes.len() && (bytes[exponent] == b'+' || bytes[exponent] == b'-') {
            exponent += 1;
        }
        let exponent_start = exponent;
        while exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
            exponent += 1;
        }
        if exponent > exponent_start {
            index = exponent;
        }
    }
    text[start..index]
        .parse::<f64>()
        .map_or(0.0, |value| value as f32)
}

pub(super) fn parse_motion(code: &str) -> LineMotion {
    let mut motion = LineMotion::default();
    let mut x = None;
    let mut y = None;
    let mut z = None;
    let mut e = None;
    for token in code.split_whitespace().skip(1) {
        let mut characters = token.chars();
        let Some(first) = characters.next() else {
            continue;
        };
        let raw_value = characters.as_str();
        if raw_value.starts_with('+') {
            continue;
        }
        let Ok(value) = raw_value.parse::<f32>() else {
            continue;
        };
        match first {
            'F' => {
                motion.has_f = true;
                motion.f_mm_s = value / 60.0;
            }
            'X' => x = Some(value),
            'Y' => y = Some(value),
            'Z' => z = Some(value),
            'E' => e = Some(value),
            _ => {}
        }
    }
    motion.x = x;
    motion.y = y;
    motion.z = z;
    motion.e = e;
    motion
}

/// Splits a buffered G0/G1 line at `percent`, rewriting the axis words of
/// both halves (`change_axis_value`, FanMover.cpp:74-89). Returns
/// `(before, after)`.
pub(super) fn split_line(
    data: &mut BufferData,
    percent: f32,
    relative_e: bool,
    xyz_digits: usize,
    e_digits: usize,
) -> (String, String) {
    let mut before = data.raw.clone();
    if data.dx != 0.0 {
        before = replace_word(&before, 'X', data.x + data.dx * percent, xyz_digits);
    }
    if data.dy != 0.0 {
        before = replace_word(&before, 'Y', data.y + data.dy * percent, xyz_digits);
    }
    if data.dz != 0.0 {
        before = replace_word(&before, 'Z', data.z + data.dz * percent, xyz_digits);
    }
    let mut after = data.raw.clone();
    if data.de != 0.0 {
        if relative_e {
            before = replace_word(&before, 'E', data.de * percent, e_digits);
            after = replace_word(&after, 'E', data.de * (1.0 - percent), e_digits);
        } else {
            before = replace_word(&before, 'E', data.e + data.de * percent, e_digits);
        }
    }
    (before, after)
}

pub(super) fn replace_word(line: &str, axis: char, value: f32, digits: usize) -> String {
    let pos = line.find(format!(" {axis}").as_str()).unwrap() + 2;
    let end = line[pos + 1..]
        .find([' ', ';'])
        .map_or(line.len(), |end| pos + 1 + end);
    let mut result = line.to_owned();
    result.replace_range(pos..end, &format!("{value:.digits$}"));
    result
}

pub(super) fn role_from_str(role: &str) -> ExtrusionRole {
    ExtrusionRole::from_name(role.trim())
}

pub(super) fn xyz_digits(high_precision: bool) -> usize {
    if high_precision { 4 } else { 3 }
}

pub(super) fn e_digits(high_precision: bool) -> usize {
    if high_precision { 6 } else { 5 }
}
