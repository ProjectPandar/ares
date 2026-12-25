mod adjustment;
mod parse;
mod range;
mod rewrite;
mod slowdown;

use adjustment::Adjustment;
pub(super) use parse::ParseSummary;

const TYPE_SET_TOOL: u32 = 1;
const TYPE_EXTRUDE_END: u32 = 1 << 1;
const TYPE_G0: u32 = 1 << 4;
const TYPE_G1: u32 = 1 << 5;
const TYPE_ADJUSTABLE: u32 = 1 << 6;
const TYPE_EXTERNAL_PERIMETER: u32 = 1 << 7;
const TYPE_HAS_F: u32 = 1 << 8;
const TYPE_WIPE: u32 = 1 << 9;
const TYPE_G4: u32 = 1 << 10;
const TYPE_G92: u32 = 1 << 11;
const TYPE_G2: u32 = 1 << 12;
const TYPE_G3: u32 = 1 << 13;
const TYPE_FAN_MARKER: u32 = 1 << 14;

#[derive(Clone, Copy)]
pub(super) struct Config {
    pub(super) enabled: bool,
    pub(super) target_time: f32,
    pub(super) minimum_speed: f32,
    pub(super) keep_outer_wall_speed: bool,
    pub(super) relative_e: bool,
    /// Preserve the `;_EXTRUDE_SET_SPEED` / `;_EXTRUDE_END` marker
    /// scaffolding for the PressureEqualizer pass (upstream keeps the
    /// markers through the cooling buffer; only the processor strips
    /// them after the equalizer consumed them).
    pub(super) keep_markers: bool,
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct ResetToolState {
    tool: usize,
    position: [f32; 7],
}

impl ResetToolState {
    pub(in crate::project_slice::gcode_emit) fn from_writer(
        writer: &super::super::motion::EmitState,
    ) -> Self {
        Self {
            tool: writer.extruders.active_id(),
            position: [
                writer.x as f32,
                writer.y as f32,
                writer.writer_z.unwrap_or(writer.layer_z) as f32,
                0.0,
                (writer.options.travel_feedrate / 60.0) as f32,
                0.0,
                0.0,
            ],
        }
    }
}

pub(super) struct State {
    adjustments: Vec<Adjustment>,
    sorted_lines: Vec<CoolingLine>,
    tool_map: Vec<usize>,
    current_tool: usize,
    toolchange_prefix: &'static str,
    position: [f32; 7],
}

impl State {
    pub(super) fn new(
        configs: Vec<(usize, Config)>,
        travel_speed: f64,
        toolchange_prefix: &'static str,
        current_tool: usize,
    ) -> Self {
        let mut position = [0.0; 7];
        position[4] = travel_speed as f32;
        let mut tool_map = vec![0; configs.last().unwrap().0 + 1];
        for (index, (tool, _)) in configs.iter().enumerate() {
            tool_map[*tool] = index;
        }
        Self {
            adjustments: configs
                .into_iter()
                .map(|(_, config)| Adjustment::new(config))
                .collect(),
            sorted_lines: Vec::new(),
            tool_map,
            current_tool,
            toolchange_prefix,
            position,
        }
    }

    /// `CoolingBuffer`'s `m_current_extruder`: the last `T<tool>` seen while
    /// parsing layer G-code (`CoolingBuffer.cpp:840-850`), retained across
    /// layers. Fan options index this logical filament id.
    pub(super) fn current_tool(&self) -> usize {
        self.current_tool
    }

    pub(super) const fn toolchange_prefix(&self) -> &'static str {
        self.toolchange_prefix
    }

    pub(super) fn reset_tool_state(&mut self, reset: ResetToolState) {
        self.current_tool = reset.tool;
        self.position = reset.position;
    }

    /// Accepted tool id bound, matching `parse::layer`'s
    /// `tool < tool_map.len()` gate.
    pub(super) fn tool_bound(&self) -> usize {
        self.tool_map.len()
    }
}

#[derive(Clone, Copy)]
struct CoolingLine {
    kind: u32,
    start: usize,
    end: usize,
    length: f32,
    feedrate: f32,
    time: f32,
    maximum_time: f32,
    slowed: bool,
}

impl CoolingLine {
    const fn new(kind: u32, start: usize, end: usize) -> Self {
        Self {
            kind,
            start,
            end,
            length: 0.0,
            feedrate: 0.0,
            time: 0.0,
            maximum_time: 0.0,
            slowed: false,
        }
    }

    fn adjustable(self) -> bool {
        self.kind & TYPE_ADJUSTABLE != 0 && self.time < self.maximum_time
    }
}

pub(super) fn prepare_layer(layer: &[u8], state: &mut State) -> (f32, ParseSummary) {
    let summary = parse::layer(layer, state);
    let layer_time = slowdown::apply(&mut state.adjustments);
    state.current_tool = summary.end_tool;
    (layer_time, summary)
}

pub(super) fn append_prepared(
    layer: &[u8],
    start_offset: usize,
    output: &mut Vec<u8>,
    state: &mut State,
) {
    let keep_markers = state.adjustments[0].config.keep_markers;
    let mut non_empty = None;
    let mut multiple_non_empty = false;
    for (idx, adj) in state.adjustments.iter().enumerate() {
        if !adj.lines.is_empty() {
            if non_empty.is_some() {
                multiple_non_empty = true;
                break;
            }
            non_empty = Some(idx);
        }
    }
    match (multiple_non_empty, non_empty) {
        (false, None) => rewrite::append_from(output, layer, start_offset, &[], keep_markers),
        (false, Some(idx)) if state.adjustments[idx].lines.is_sorted_by_key(|l| l.start) => {
            rewrite::append_from(
                output,
                layer,
                start_offset,
                &state.adjustments[idx].lines,
                keep_markers,
            );
        }
        _ => {
            state.sorted_lines.clear();
            for adj in &state.adjustments {
                state.sorted_lines.extend_from_slice(&adj.lines);
            }
            if !state.sorted_lines.is_sorted_by_key(|line| line.start) {
                state.sorted_lines.sort_unstable_by_key(|line| line.start);
            }
            rewrite::append_from(
                output,
                layer,
                start_offset,
                &state.sorted_lines,
                keep_markers,
            );
        }
    }
}

pub(super) fn rewrite_layer(
    layer: &[u8],
    output: &mut Vec<u8>,
    state: &mut State,
) -> (f32, ParseSummary) {
    let (layer_time, summary) = prepare_layer(layer, state);
    append_prepared(layer, 0, output, state);
    (layer_time, summary)
}
