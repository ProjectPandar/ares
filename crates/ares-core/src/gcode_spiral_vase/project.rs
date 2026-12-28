mod input;
mod smoothing;

use crate::Point2;
use input::{
    Command, Movement, ParsedLine, ReaderState, layer_z_and_height, total_extrusion_length,
};
use smoothing::{PreviousLayerIndex, SmoothRequest, smooth_line};

const SOURCE_EPSILON_MM: f32 = 1e-4;
const PART_FAN_MARKER: &str = ";__ARES_PART_FAN_STATE__";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProjectSpiralVaseConfig {
    pub(crate) enabled: bool,
    pub(crate) smooth_xy: bool,
    pub(crate) max_xy_smoothing: f64,
    pub(crate) starting_flow_ratio: f64,
    pub(crate) finishing_flow_ratio: f64,
    pub(crate) resolution: f64,
    pub(crate) relative_e: bool,
    pub(crate) high_precision: bool,
    pub(crate) z_offset: f64,
}

impl ProjectSpiralVaseConfig {
    fn minimum_segment_length(self) -> f32 {
        SOURCE_EPSILON_MM.max(2.0 * self.resolution as f32)
    }

    fn xyz_digits(self) -> usize {
        if self.high_precision { 4 } else { 3 }
    }

    fn e_digits(self) -> usize {
        if self.high_precision { 6 } else { 5 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProjectSpiralVaseLayer {
    pub(crate) start: usize,
    pub(crate) enabled: bool,
    pub(crate) final_layer: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectSpiralVaseRunState {
    config: ProjectSpiralVaseConfig,
    reader: ReaderState,
    previous_layer: Vec<Point2>,
    vase_enabled: bool,
}

impl ProjectSpiralVaseRunState {
    pub(crate) fn new(config: ProjectSpiralVaseConfig) -> Self {
        let reader = ReaderState::with_z_offset(config.z_offset);
        Self {
            config,
            reader,
            previous_layer: Vec::new(),
            vase_enabled: false,
        }
    }

    /// Ports the serial vase filter boundary at `GCode.cpp:3693-3705`, before
    /// cooling, and `GCode/SpiralVase.cpp:66-216`'s full-layer transform.
    pub(crate) fn process_layer(&mut self, output: &mut Vec<u8>, layer: ProjectSpiralVaseLayer) {
        // `GCode.cpp:3569-3570`: without `spiral_mode` there is no filter and no reader to feed.
        if !self.config.enabled {
            return;
        }
        let input = std::str::from_utf8(&output[layer.start..])
            .expect("generated G-code is UTF-8")
            .to_owned();
        let enabled = self.config.enabled && layer.enabled;
        if !enabled {
            self.vase_enabled = false;
            self.observe(&input);
            return;
        }

        let transition_in = !self.vase_enabled && self.config.relative_e;
        self.vase_enabled = true;
        let (base_z, layer_height) =
            layer_z_and_height(&input, &self.reader, self.config.relative_e).unwrap_or((0.0, 0.0));
        let total_length = total_extrusion_length(&input, &self.reader, self.config.relative_e);
        let minimum_segment_length = self.config.minimum_segment_length();
        let xyz_digits = self.config.xyz_digits();
        let e_digits = self.config.e_digits();
        let transition_out = layer.final_layer && self.config.relative_e;
        let smooth = self.config.smooth_xy && self.config.max_xy_smoothing > 0.0;
        let previous_index = smooth.then(|| PreviousLayerIndex::new(&self.previous_layer));
        let mut length = 0.0_f32;
        let mut current_layer = Vec::new();
        let mut last_emitted = self
            .previous_layer
            .last()
            .map_or([0.0_f32; 2], |p| [p.x() as f32, p.y() as f32]);
        let mut transformed = String::new();
        let mut transition = String::new();

        for line in input.lines() {
            let parsed = ParsedLine::parse(line);
            let movement = Movement::from(&self.reader, &parsed, self.config.relative_e);
            self.reader.apply(&parsed, self.config.relative_e);

            if parsed.command != Some(Command::G1) {
                push_passthrough(&mut transformed, &mut transition, line, transition_out);
                continue;
            }
            if movement.retracting
                || (movement.extruding && (movement.xy_distance as f32) < minimum_segment_length)
            {
                continue;
            }
            if parsed.z.is_some() && !parsed.has_xy() {
                // `SpiralVase.cpp:136-141`: every remaining Z-only G1 is kept
                // and rewritten to the layer base z (`line.set(Z, z)`).
                push_line(
                    &mut transformed,
                    &set_word(line, 'Z', format_z(base_z, xyz_digits)),
                );
                continue;
            }
            if !parsed.has_xy() {
                push_passthrough(&mut transformed, &mut transition, line, transition_out);
                continue;
            }
            // `SpiralVase.cpp:192-200`: omit XY travels so consecutive loops
            // blend at their seam.
            if !movement.extruding || movement.xy_distance <= 0.0 {
                continue;
            }

            length += movement.xy_distance as f32;
            let progress = if total_length > 0.0 {
                length / total_length
            } else {
                1.0_f32
            };
            let mut normal = line.to_owned();
            if transition_in && let Some(e) = parsed.e {
                let starting = self.config.starting_flow_ratio as f32;
                let factor = starting + progress * (1.0 - starting);
                normal = set_word(
                    &normal,
                    'E',
                    format_e(f64::from(e as f32 * factor), e_digits),
                );
            } else if transition_out {
                let finishing = self.config.finishing_flow_ratio as f32;
                let factor = finishing + (1.0 - progress) * (1.0 - finishing);
                let tapered = parsed.e.map_or_else(
                    || line.to_owned(),
                    |e| set_word(line, 'E', format_e(f64::from(e as f32 * factor), e_digits)),
                );
                push_line(&mut transition, &tapered);
            }
            let target_z = f64::from(base_z as f32 + progress * layer_height as f32);
            normal = set_word(&normal, 'Z', format_z(target_z, xyz_digits));
            if let Some(previous_layer) = previous_index.as_ref() {
                normal = smooth_line(
                    SmoothRequest {
                        normal,
                        movement,
                        progress,
                        previous_layer,
                        maximum_distance: self.config.max_xy_smoothing as f32,
                        minimum_segment_length,
                        xyz_digits,
                        e_digits,
                    },
                    &mut last_emitted,
                    &mut current_layer,
                )
                .unwrap_or_default();
            }
            push_line(&mut transformed, &normal);
        }

        self.previous_layer = current_layer;
        output.truncate(layer.start);
        output.extend_from_slice(transformed.as_bytes());
        output.extend_from_slice(transition.as_bytes());
    }

    fn observe(&mut self, input: &str) {
        for line in input.lines() {
            self.reader
                .apply(&ParsedLine::parse(line), self.config.relative_e);
        }
    }
}

fn set_word(line: &str, letter: char, value: String) -> String {
    // Port of `GCodeReader::GCodeLine::set` (`GCodeReader.cpp:323-357`):
    // an existing ` L` word's numeric text is replaced in place; a missing
    // word is inserted directly after the command (the first space).
    let needle = format!(" {letter}");
    let mut raw = line.to_owned();
    if let Some(pos) = raw.find(&needle) {
        let start = pos + needle.len();
        let end = raw[start..]
            .find(' ')
            .map_or(raw.len(), |offset| start + offset);
        raw.replace_range(start..end, &value);
    } else {
        let insertion = format!("{needle}{value}");
        match raw.find(' ') {
            Some(pos) => raw.insert_str(pos, &insertion),
            None => raw.push_str(&insertion),
        }
    }
    raw
}

fn word_value(line: &str, letter: char) -> Option<f64> {
    line.split(';')
        .next()?
        .split_whitespace()
        .find_map(|word| word.strip_prefix(letter)?.parse().ok())
}

fn push_line(output: &mut String, line: &str) {
    output.push_str(line);
    output.push('\n');
}

fn push_passthrough(
    transformed: &mut String,
    transition: &mut String,
    line: &str,
    transition_out: bool,
) {
    push_line(transformed, line);
    if transition_out && line != PART_FAN_MARKER {
        push_line(transition, line);
    }
}

fn format_axis(value: f64, digits: usize) -> String {
    format!("{:.*}", digits, value as f32)
}
fn format_z(value: f64, digits: usize) -> String {
    format!("{:.*}", digits, value as f32)
}
fn format_e(value: f64, digits: usize) -> String {
    format!("{:.*}", digits, value as f32)
}
