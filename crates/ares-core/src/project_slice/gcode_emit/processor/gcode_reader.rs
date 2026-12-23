//! Shared G-code word scanner, G28 axis parsing and startup position scan
//! (`GCodeReader.cpp:63-130`, `GCodeProcessor.cpp:6447-6481,3958-3964`).

use super::motion::MotionState;

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct AxisWords {
    values: [Option<f64>; 26],
    present: u32,
    valid: u32,
}

impl AxisWords {
    pub(in crate::project_slice::gcode_emit) fn raw_present(&self, letter: u8) -> bool {
        self.present & (1 << (letter - b'A')) != 0
    }

    pub(in crate::project_slice::gcode_emit) fn has(&self, letter: u8) -> bool {
        self.valid & (1 << (letter - b'A')) != 0
    }

    pub(in crate::project_slice::gcode_emit) fn value(&self, letter: u8) -> Option<f64> {
        self.values[usize::from(letter - b'A')]
    }
}

/// Parses the uppercase axis words after the command word.
pub(in crate::project_slice::gcode_emit) fn parse_axis_words(rest: &[u8]) -> AxisWords {
    let mut words = AxisWords::default();
    let mut index = 0;
    while index < rest.len() {
        let letter = rest[index];
        if matches!(letter, b' ' | b'\t') {
            index += 1;
            continue;
        }
        if ends_gcode_line(letter) {
            break;
        }
        if !letter.is_ascii_uppercase() {
            index = skip_word(rest, index);
            continue;
        }
        let slot = usize::from(letter - b'A');
        words.present |= 1 << slot;
        let start = index + 1;
        let parsed = number_end(rest, start)
            .filter(|&end| end_of_word(rest.get(end)))
            .and_then(|end| {
                std::str::from_utf8(&rest[start..end])
                    .ok()
                    .and_then(|text| text.parse::<f64>().ok())
                    .map(|value| (end, value))
            });
        if let Some((end, value)) = parsed {
            words.valid |= 1 << slot;
            words.values[slot] = Some(value);
            index = end;
        } else {
            index = skip_word(rest, start);
        }
    }
    words
}

pub(in crate::project_slice::gcode_emit) struct StartupPosition {
    pub(in crate::project_slice::gcode_emit) x: f64,
    pub(in crate::project_slice::gcode_emit) y: f64,
    pub(in crate::project_slice::gcode_emit) z: f64,
    pub(in crate::project_slice::gcode_emit) xy_known: bool,
    pub(in crate::project_slice::gcode_emit) z_known: bool,
}

/// `GCodeProcessor::get_current_position` (`GCodeProcessor.cpp:3958-3964`)
/// over the synchronously emitted start G-code stream.
pub(in crate::project_slice::gcode_emit) fn scan_startup_position(
    output: &[u8],
    gcode_flavor: crate::GCodeFlavor,
) -> StartupPosition {
    let mut state = MotionState {
        gcode_flavor,
        ..MotionState::default()
    };
    for raw in output.split(|&byte| byte == b'\n' || byte == b'\r') {
        let Ok(raw) = std::str::from_utf8(raw) else {
            continue;
        };
        let code = raw.split(';').next().unwrap_or_default().trim();
        if let Some(command) = code.split_whitespace().next() {
            scan_startup_command(&mut state, code, command);
        }
    }
    StartupPosition {
        x: state.position[0],
        y: state.position[1],
        z: state.position[2],
        xy_known: state.axis_position_known[0] && state.axis_position_known[1],
        z_known: state.axis_position_known[2],
    }
}

fn scan_startup_command(state: &mut MotionState, code: &str, command: &str) {
    let words = || parse_axis_words(&code.as_bytes()[command.len()..]);
    match command {
        "G2" | "G3" => {
            if arc_has_fitting(&words()) {
                state.motion(code);
            }
        }
        "M132" => {
            let words = words();
            for (letter, axis) in [(b'X', 0), (b'Y', 1), (b'Z', 2)] {
                state.origin[axis] = if words.raw_present(letter) {
                    0.0
                } else {
                    state.origin[axis]
                };
            }
        }
        _ => {
            state.motion(code);
        }
    }
}

fn arc_has_fitting(words: &AxisWords) -> bool {
    if words.raw_present(b'R') {
        words.value(b'R').is_some_and(|radius| radius != 0.0)
    } else if words.raw_present(b'I') || words.raw_present(b'J') {
        (!words.raw_present(b'I') || words.has(b'I'))
            && (!words.raw_present(b'J') || words.has(b'J'))
    } else {
        false
    }
}

fn ends_gcode_line(byte: u8) -> bool {
    matches!(byte, b';' | b'\r' | b'\n' | b'\0')
}

pub(in crate::project_slice::gcode_emit) fn skip_word(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && !is_word_end(bytes[index]) {
        index += 1;
    }
    index
}

pub(in crate::project_slice::gcode_emit) fn end_of_word(byte: Option<&u8>) -> bool {
    byte.is_none_or(|&byte| is_word_end(byte))
}

fn is_word_end(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\0' | b';' | b'\r' | b'\n')
}

pub(in crate::project_slice::gcode_emit) fn number_end(
    bytes: &[u8],
    start: usize,
) -> Option<usize> {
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

fn mark_axis(byte: u8, homed: &mut [bool; 3]) {
    let axis = match byte.to_ascii_uppercase() {
        b'X' => 0,
        b'Y' => 1,
        b'Z' => 2,
        _ => return,
    };
    homed[axis] = true;
}

/// G28 homing expansion axis selection (`GCodeProcessor::process_G28`,
/// `GCodeProcessor.cpp:6483-6517`).
pub(in crate::project_slice::gcode_emit) fn homed_axes(code: &str) -> [bool; 3] {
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
