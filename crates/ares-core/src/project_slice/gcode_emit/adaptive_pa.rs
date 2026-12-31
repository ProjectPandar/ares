//! `AdaptivePAProcessor`, after cooling and fan movement.

mod model;
mod pchip;
mod scan;
pub(crate) mod validation;

use super::PreparedPostClassicTraversal;
use crate::options::{ProjectSettings, vector_at};
use regex::Regex;
use std::io::Write;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Options {
    pub(super) enabled: bool,
    pub(super) overhangs: bool,
}

impl Options {
    pub(super) fn new(
        full: &ProjectSettings,
        tool: usize,
        calibration: Option<crate::CalibParams>,
    ) -> Self {
        let is_pa_calib = calibration.is_some_and(|params| {
            matches!(
                params.mode,
                crate::CalibMode::PaLine | crate::CalibMode::PaPattern | crate::CalibMode::PaTower
            )
        });
        let enabled = !is_pa_calib && enabled(full, tool);
        // GCode.cpp:9790 short-circuits before reading overhangs.
        let overhangs = enabled
            && vector_at::bool_def(
                &full.filament.gcode.adaptive_pressure_advance_overhangs.0,
                tool,
                "adaptive_pressure_advance_overhangs",
            );
        Self { enabled, overhangs }
    }
}

pub(super) fn enabled(full: &ProjectSettings, column: usize) -> bool {
    let filament = &full.filament.gcode;
    vector_at::bool_def(
        &filament.enable_pressure_advance.0,
        column,
        "enable_pressure_advance",
    ) && vector_at::bool_def(
        &filament.adaptive_pressure_advance.0,
        column,
        "adaptive_pressure_advance",
    )
}

/// `AdaptivePAProcessor.cpp:52-55`: enabled when any filament column has both
/// `adaptive_pressure_advance` and `enable_pressure_advance` set.
pub(super) fn any_enabled(full: &ProjectSettings) -> bool {
    let filament = &full.filament.gcode;
    let indices = filament
        .adaptive_pressure_advance
        .0
        .len()
        .max(filament.enable_pressure_advance.0.len());
    (0..indices).any(|column| enabled(full, column))
}

// `ConfigOptionVector::get_at` broadcasts the first value for a short vector.
fn at<T>(values: &[T], tool: usize) -> &T {
    values.get(tool).unwrap_or(&values[0])
}

pub(super) fn process_into(
    layers: &[u8],
    traversal: &PreparedPostClassicTraversal,
    state: &super::motion::EmitState,
    out: &mut Vec<u8>,
) {
    let full = &traversal.resolved.views.full;
    if !any_enabled(full) || full.process.print.spiral_mode.0 {
        out.extend_from_slice(layers);
        return;
    }
    let mut processor = Processor {
        models: std::collections::BTreeMap::new(),
        full,
        is_bbl: super::tags::Tags::of(traversal).is_bbl(),
        previous: 0.0,
        current_speed: 0.0,
        modal_speed: 0.0,
        last_tool: None,
    };
    let text = std::str::from_utf8(layers).expect("generated G-code is UTF-8");
    let marker = format!("{}\n", super::tags::Tags::of(traversal).layer_change());
    let mut chunk_start = None;
    let mut resets = state.adaptive_pa_resets.iter().peekable();
    let mut layer = 0;
    let mut lines = Vec::new();
    for (offset, _) in text.match_indices(&marker) {
        if offset != 0 && text.as_bytes()[offset - 1] != b'\n' {
            continue;
        }
        if let Some(start) = chunk_start {
            processor.reset(layer, &mut resets);
            processor.layer(&text[start..offset], &mut lines, out);
            layer += 1;
        } else {
            out.extend_from_slice(&layers[..offset]);
        }
        chunk_start = Some(offset);
    }
    if let Some(start) = chunk_start {
        processor.reset(layer, &mut resets);
        processor.layer(&text[start..], &mut lines, out);
    } else {
        out.extend_from_slice(layers);
    }
}

enum CachedModel {
    Disabled,
    Failed,
    Ready(model::Model),
}

struct Processor<'a> {
    models: std::collections::BTreeMap<usize, CachedModel>,
    full: &'a ProjectSettings,
    is_bbl: bool,
    previous: f64,
    current_speed: f64,
    modal_speed: f64,
    last_tool: Option<usize>,
}

impl Processor<'_> {
    /// `AdaptivePAProcessor::getInterpolator` (`:60-68`): lazily build and
    /// cache the interpolator for each encountered `config_index`.
    fn interpolator(&mut self, config_index: usize) -> &CachedModel {
        let full = self.full;
        self.models.entry(config_index).or_insert_with(|| {
            if !enabled(full, config_index) {
                return CachedModel::Disabled;
            }
            match model::Model::parse(vector_at::str_or(
                &full.filament.gcode.adaptive_pressure_advance_model.0,
                config_index,
                "",
            )) {
                Some(model) => CachedModel::Ready(model),
                None => CachedModel::Failed,
            }
        })
    }
    fn reset<'a>(
        &mut self,
        layer: usize,
        resets: &mut std::iter::Peekable<impl Iterator<Item = &'a (usize, f64)>>,
    ) {
        while resets.peek().is_some_and(|&&(index, _)| index <= layer) {
            self.previous = resets.next().expect("peeked reset").1;
        }
    }

    fn layer<'a>(&mut self, text: &'a str, lines: &mut Vec<&'a str>, output: &mut Vec<u8>) {
        lines.clear();
        lines.extend(text.split_terminator('\n'));
        let mut wiping = false;
        for (index, line) in lines.iter().enumerate() {
            if line.contains("WIPE_START") {
                wiping = true;
            }
            if !wiping && let Some(speed) = scan::feedrate(line) {
                self.current_speed = speed;
            }
            if let Some(speed) = scan::move_feedrate(line) {
                self.modal_speed = speed;
            }
            if line.contains("WIPE_END") {
                wiping = false;
            }
            if !line.starts_with("; PA_CHANGE") {
                output.extend_from_slice(line.as_bytes());
                output.push(b'\n');
                continue;
            }
            self.tag(line, &lines[index + 1..], output);
        }
    }

    fn tag(&mut self, line: &str, following: &[&str], output: &mut Vec<u8>) {
        static TAG: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"; PA_CHANGE:T([0-9]+) MM3MM:([0-9]*\.[0-9]+) ACCEL:([0-9]+) BR:([0-9]+) RC:([0-9]+) OV:([0-9]+)",
            )
            .expect("upstream PA tag expression")
        });
        let Some(tag) = TAG.captures(line) else {
            return;
        };
        let tool = tag[1].parse::<usize>().expect("matched tool");
        let flow = tag[2].parse::<f64>().expect("matched flow");
        let acceleration = tag[3].parse::<f64>().expect("matched acceleration");
        let bridge = &tag[4] != "0";
        let overhang = &tag[6] != "0";
        let changed_tool = self.last_tool != Some(tool);
        self.last_tool = Some(tool);
        let speeds = scan::lookahead(following, self.current_speed, self.modal_speed);
        self.current_speed = speeds.current;
        let full = self.full;
        let filament = &full.filament.gcode;
        let default = if vector_at::bool_def(
            &filament.enable_pressure_advance.0,
            tool,
            "enable_pressure_advance",
        ) {
            at(&filament.pressure_advance.0, tool).0
        } else {
            0.0
        };
        let mut used_speed = 0.0;
        let mut predicted = default;
        let comments = full.process.print.gcode_comments.0;
        match self.interpolator(tool) {
            CachedModel::Ready(model) => {
                used_speed = if !overhang {
                    speeds.maximum.max(speeds.current)
                } else if speeds.current == 0.0 || speeds.next == 0.0 {
                    speeds.current.max(speeds.next)
                } else {
                    speeds.current.min(speeds.next)
                };
                predicted = model.predict(flow * used_speed, acceleration);
                if bridge && at(&filament.adaptive_pressure_advance_bridges.0, tool).0 > 1e-4 {
                    predicted = at(&filament.adaptive_pressure_advance_bridges.0, tool).0;
                }
                if predicted < 0.0 && comments {
                    output.extend_from_slice(
                        b"; APA: Interpolation failed, using fallback pressure advance value\n",
                    );
                }
                if predicted < 0.0 {
                    predicted = default;
                }
            }
            CachedModel::Failed if comments => {
                output.extend_from_slice(
                    b"; APA: Interpolator setup failed, using default pressure advance\n",
                );
            }
            CachedModel::Disabled if comments => {
                output.extend_from_slice(b"; APA: Tool doesnt have APA enabled\n");
            }
            CachedModel::Failed | CachedModel::Disabled => {}
        }
        if comments {
            output.extend_from_slice(line.as_bytes());
            output.push(b'\n');
            if bridge && at(&filament.adaptive_pressure_advance_bridges.0, tool).0 > 1e-4 {
                output.extend_from_slice(b"; APA Model Override (bridge)\n");
            }
            writeln!(output, "; APA Current Speed: {:.6}\n; APA Next Speed: {:.6}\n; APA Max Next Speed: {:.6}\n; APA Speed Used: {used_speed:.6}\n; APA Flow rate: {:.6}\n; APA Prev PA: {:.6} New PA: {predicted:.6}",
                    speeds.current, speeds.next, speeds.maximum, flow * speeds.maximum, self.previous).unwrap();
        }
        if changed_tool || (predicted - self.previous).abs() > 1e-4 {
            output.extend_from_slice(
                super::pressure_advance::command(
                    predicted,
                    self.full.printer.gcode.gcode_flavor,
                    self.is_bbl,
                    None,
                )
                .as_bytes(),
            );
            self.previous = predicted;
        }
    }
}
