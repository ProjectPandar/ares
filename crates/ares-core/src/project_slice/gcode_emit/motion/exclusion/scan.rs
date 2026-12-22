//! GCodeProcessor endpoint tracking for `GCode.cpp:4570-4575`.
//!
//! The pending startup position uses `GCodeProcessor::get_current_position()`
//! (`GCodeProcessor.cpp:3950-3970`) right after the start g-code is emitted.
//! This mirrors the word-oriented parser used by `GCodeReader::parse_buffer`:
//! absolute moves establish axis certainty from the G92 origin, relative moves
//! leave certainty untouched, G28 clears the homed axes, G92 rebases the
//! current endpoint into the origin, G2/G3 need an arc fitting word, and M132
//! clears selected origins.

pub(super) struct StartupPosition {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) z: f64,
    pub(super) xy_known: bool,
    pub(super) z_known: bool,
}

pub(super) fn scan(output: &[u8]) -> StartupPosition {
    let mut scanner = Scanner::default();
    for raw in output.split(|&byte| byte == b'\n' || byte == b'\r') {
        if !raw.is_empty() {
            scanner.line(raw);
        }
    }
    scanner.finish()
}

struct Scanner {
    position: [f64; 3],
    origin: [f64; 3],
    position_known: [bool; 3],
    origin_known: [bool; 3],
    absolute: bool,
    inches: bool,
}

impl Default for Scanner {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            origin: [0.0; 3],
            position_known: [false; 3],
            origin_known: [true; 3],
            absolute: true,
            inches: false,
        }
    }
}

#[derive(Default)]
struct Params {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    e: bool,
    i_word: bool,
    i: Option<f64>,
    j_word: bool,
    j: Option<f64>,
    r_word: bool,
    r: Option<f64>,
    unknown_axis: bool,
}

impl Scanner {
    fn line(&mut self, raw: &[u8]) {
        let Ok(raw) = std::str::from_utf8(raw) else {
            return;
        };
        let signal = raw.split(';').next().unwrap_or("");
        let line = signal.trim_start_matches([' ', '\t']);
        let split = line.find([' ', '\t']).unwrap_or(line.len());
        let command = &line[..split];
        let params = parse_params(&line[split..]);
        match command {
            "G20" | "g20" => self.inches = true,
            "G21" | "g21" => self.inches = false,
            "G90" | "g90" => self.absolute = true,
            "G91" | "g91" => self.absolute = false,
            "G92" | "g92" => self.g92(&params),
            "G28" | "g28" => self.g28(raw),
            "G0" | "g0" | "G1" | "g1" => self.linear_move(&params),
            "G2" | "g2" | "G3" | "g3" => self.arc_move(&params),
            "M132" | "m132" => self.m132(&line[split..]),
            _ => {}
        }
    }

    fn g28(&mut self, raw: &str) {
        let homed = g28_homed_axes(raw);
        let found = homed.iter().any(|&axis| axis);
        for (index, &axis_homed) in homed.iter().enumerate() {
            if found && !axis_homed {
                continue;
            }
            if self.absolute {
                self.position[index] = self.origin[index];
                self.position_known[index] = self.origin_known[index];
            }
            self.position_known[index] = false;
            self.origin_known[index] = true;
        }
    }

    fn g92(&mut self, params: &Params) {
        let scale = self.unit_scale();
        let mut any = false;
        for (index, value) in [params.x, params.y, params.z].into_iter().enumerate() {
            if let Some(value) = value {
                self.origin_known[index] = self.position_known[index];
                self.origin[index] = self.position[index] - value * scale;
                any = true;
            }
        }
        if params.e {
            any = true;
        }
        if !any && !params.unknown_axis {
            for index in 0..3 {
                self.origin_known[index] = self.position_known[index];
                self.origin[index] = self.position[index];
            }
        }
    }

    fn linear_move(&mut self, params: &Params) {
        let scale = self.unit_scale();
        for (index, value) in [params.x, params.y, params.z].into_iter().enumerate() {
            let Some(value) = value else {
                continue;
            };
            let scaled = value * scale;
            if self.absolute {
                self.position[index] = self.origin[index] + scaled;
                self.position_known[index] = self.origin_known[index];
            } else {
                self.position[index] += scaled;
            }
        }
    }

    fn arc_move(&mut self, params: &Params) {
        if params.r_word {
            if !matches!(params.r, Some(radius) if radius != 0.0) {
                return;
            }
        } else if params.i_word || params.j_word {
            if (params.i_word && params.i.is_none()) || (params.j_word && params.j.is_none()) {
                return;
            }
        } else {
            return;
        }
        self.linear_move(params);
    }

    fn m132(&mut self, rest: &str) {
        for (index, letter) in (*b"XYZ").into_iter().enumerate() {
            if has_word(rest, letter) {
                self.origin[index] = 0.0;
            }
        }
    }

    fn unit_scale(&self) -> f64 {
        if self.inches { 25.4 } else { 1.0 }
    }

    fn finish(self) -> StartupPosition {
        StartupPosition {
            x: self.position[0],
            y: self.position[1],
            z: self.position[2],
            xy_known: self.position_known[0] && self.position_known[1],
            z_known: self.position_known[2],
        }
    }
}

fn g28_homed_axes(raw: &str) -> [bool; 3] {
    let mut homed = [false; 3];
    let command_end = raw.find([' ', '\t', ';']);
    let mut pos = command_end.unwrap_or(raw.len());
    let bytes = raw.as_bytes();
    while pos < bytes.len() {
        while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t') {
            pos += 1;
        }
        if pos >= bytes.len() || bytes[pos] == b';' {
            break;
        }
        let end = raw[pos..]
            .find([' ', '\t', ';'])
            .map_or(bytes.len(), |offset| pos + offset);
        let word = &raw[pos..end];
        let compact = !word.is_empty()
            && word
                .bytes()
                .all(|byte| matches!(byte.to_ascii_uppercase(), b'X' | b'Y' | b'Z'));
        if compact {
            for byte in word.bytes() {
                let upper = byte.to_ascii_uppercase();
                homed[usize::from(upper - b'X')] = true;
            }
        } else if !word.is_empty() {
            let upper = word.as_bytes()[0].to_ascii_uppercase();
            let numeric =
                word.len() > 1 && matches!(word.as_bytes()[1], b'0'..=b'9' | b'+' | b'-' | b'.');
            if (b'X'..=b'Z').contains(&upper) && numeric {
                homed[usize::from(upper - b'X')] = true;
            }
        }
        if end >= bytes.len() || bytes[end] == b';' {
            break;
        }
        pos = end;
    }
    homed
}

fn has_word(rest: &str, letter: u8) -> bool {
    let bytes = rest.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        while index < bytes.len() && matches!(bytes[index], b' ' | b'\t') {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        if bytes[index] == letter {
            return true;
        }
        while index < bytes.len() && !matches!(bytes[index], b' ' | b'\t') {
            index += 1;
        }
    }
    false
}

fn parse_params(rest: &str) -> Params {
    let bytes = rest.as_bytes();
    let mut params = Params::default();
    let mut index = 0;
    while index < bytes.len() {
        if matches!(bytes[index], b' ' | b'\t') {
            index += 1;
            continue;
        }
        if bytes[index] == b'I' {
            params.i_word = true;
        } else if bytes[index] == b'J' {
            params.j_word = true;
        } else if bytes[index] == b'R' {
            params.r_word = true;
        }
        let letter = bytes[index];
        let known = matches!(
            letter,
            b'X' | b'Y' | b'Z' | b'E' | b'F' | b'I' | b'J' | b'P'
        );
        if !known && !letter.is_ascii_uppercase() {
            index = skip_word(bytes, index);
            continue;
        }
        let start = index + 1;
        let Some(end) = number_end(bytes, start).filter(|&end| end_of_word(bytes.get(end))) else {
            index = skip_word(bytes, index + 1);
            continue;
        };
        let Some(value) = rest[start..end].parse::<f64>().ok() else {
            index = skip_word(bytes, index + 1);
            continue;
        };
        match letter {
            b'X' => params.x = Some(value),
            b'Y' => params.y = Some(value),
            b'Z' => params.z = Some(value),
            b'E' => params.e = true,
            b'I' => params.i = Some(value),
            b'J' => params.j = Some(value),
            b'R' => {
                params.r = Some(value);
                params.unknown_axis = true;
            }
            b'F' | b'P' => {}
            _ => params.unknown_axis = true,
        }
        index = end;
    }
    params
}

fn skip_word(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && !matches!(bytes[index], b' ' | b'\t') {
        index += 1;
    }
    index
}

fn end_of_word(byte: Option<&u8>) -> bool {
    byte.is_none_or(|&byte| matches!(byte, b' ' | b'\t'))
}

fn number_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    if index < bytes.len() && matches!(bytes[index], b'+' | b'-') {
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
