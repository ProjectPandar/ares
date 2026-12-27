#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ReaderState {
    x: f64,
    y: f64,
    z: f64,
    e: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Command {
    G1,
    G92,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ParsedLine {
    pub(super) command: Option<Command>,
    pub(super) x: Option<f64>,
    pub(super) y: Option<f64>,
    pub(super) z: Option<f64>,
    pub(super) e: Option<f64>,
}

impl ParsedLine {
    pub(super) fn parse(line: &str) -> Self {
        let mut parsed = Self::default();
        for (index, word) in line
            .split(';')
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .enumerate()
        {
            if index == 0 {
                parsed.command = match word {
                    "G1" | "G01" => Some(Command::G1),
                    "G92" => Some(Command::G92),
                    _ => None,
                };
                continue;
            }
            let mut chars = word.chars();
            let Some(letter) = chars.next() else {
                continue;
            };
            match letter {
                'X' => parsed.x = chars.as_str().parse().ok().or(parsed.x),
                'Y' => parsed.y = chars.as_str().parse().ok().or(parsed.y),
                'Z' => parsed.z = chars.as_str().parse().ok().or(parsed.z),
                'E' => {
                    parsed.e = chars
                        .as_str()
                        .parse::<f32>()
                        .ok()
                        .map(f64::from)
                        .or(parsed.e);
                }
                _ => {}
            }
        }
        parsed
    }

    pub(super) const fn has_xy(self) -> bool {
        self.x.is_some() || self.y.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Movement {
    pub(super) target_x: f64,
    pub(super) target_y: f64,
    pub(super) xy_distance: f64,
    pub(super) extruding: bool,
    pub(super) retracting: bool,
}

impl Movement {
    pub(super) fn from(reader: &ReaderState, line: &ParsedLine, relative_e: bool) -> Self {
        let target_x = line.x.unwrap_or(reader.x);
        let target_y = line.y.unwrap_or(reader.y);
        let dx = target_x as f32 - reader.x as f32;
        let dy = target_y as f32 - reader.y as f32;
        let e_delta = line
            .e
            .map_or(0.0, |e| if relative_e { e } else { e - reader.e });
        Self {
            target_x,
            target_y,
            xy_distance: f64::from((dx * dx + dy * dy).sqrt()),
            extruding: e_delta > f64::EPSILON,
            retracting: e_delta < -f64::EPSILON,
        }
    }
}

impl ReaderState {
    pub(super) fn with_z_offset(z_offset: f64) -> Self {
        Self {
            z: f64::from(z_offset as f32),
            ..Self::default()
        }
    }

    pub(super) fn apply(&mut self, line: &ParsedLine, relative_e: bool) {
        if !matches!(line.command, Some(Command::G1 | Command::G92)) {
            return;
        }
        if let Some(x) = line.x {
            self.x = x;
        }
        if let Some(y) = line.y {
            self.y = y;
        }
        if let Some(z) = line.z {
            self.z = z;
        }
        if let Some(e) = line.e {
            self.e = if relative_e && line.command == Some(Command::G1) {
                self.e + e
            } else {
                e
            };
        }
    }
}

pub(super) fn layer_z_and_height(
    input: &str,
    initial: &ReaderState,
    relative_e: bool,
) -> Option<(f64, f64)> {
    let mut reader = initial.clone();
    // GCodeReader exposes float axis values and deltas (`GCodeReader.hpp:44–60,76–79`).
    // Use that precision for the Z scan in `SpiralVase.cpp:99–117`.
    let mut layer_z: Option<f32> = None;
    let mut layer_height = 0.0_f32;
    for line in input.lines() {
        let parsed = ParsedLine::parse(line);
        let movement = Movement::from(&reader, &parsed, relative_e);
        if parsed.command == Some(Command::G1)
            && !movement.extruding
            && let Some(z) = parsed.z
        {
            let z = z as f32;
            layer_height += z - reader.z as f32;
            layer_z.get_or_insert(z);
        }
        reader.apply(&parsed, relative_e);
    }
    layer_z.map(|z| (f64::from(z - layer_height), f64::from(layer_height)))
}

pub(super) fn total_extrusion_length(input: &str, initial: &ReaderState, relative_e: bool) -> f32 {
    let mut reader = initial.clone();
    let mut total = 0.0_f32;
    for line in input.lines() {
        let parsed = ParsedLine::parse(line);
        let movement = Movement::from(&reader, &parsed, relative_e);
        if parsed.command == Some(Command::G1) && movement.extruding {
            total += movement.xy_distance as f32;
        }
        reader.apply(&parsed, relative_e);
    }
    total
}
