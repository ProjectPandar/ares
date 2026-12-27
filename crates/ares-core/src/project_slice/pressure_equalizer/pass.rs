//! The per-layer pass driver: `process_layer(gcode)` +
//! `advance_segment_beyond_small_gap` (`PressureEqualizer.cpp:96-200`).

use super::emitter::{OutputBuffer, output_gcode_line};
use super::limiter::{RateSlope, adjust_volumetric_rate};
use super::line::{GCodeLine, LineParser};
use super::{MAX_IGNORED_GAP_BETWEEN_EXTRUDING_SEGMENTS, MAX_LOOK_BACK_LIMIT};
use crate::ExtrusionRole;
use crate::project_slice::gcode_emit::cooling::PART_FAN_MARKER;

const ROLE_COUNT: usize = 20;

/// The pass state — one instance per print, buffering the previous
/// layer's G-code (`process_layer(LayerResult&&)` semantics,
/// `PressureEqualizer.cpp:176-200`).
pub(crate) struct PressureEqualizerPass {
    parser: LineParser,
    slopes: [RateSlope; ROLE_COUNT],
    smoothing_external_perimeter_only: bool,
    max_segment_length: f32,
    use_relative_e_distances: bool,
    high_precision: bool,
    lines: Vec<GCodeLine>,
    /// `!m_layer_results.empty()`: a processed layer is held back.
    pending: bool,
    /// Internal part-fan marker of the held-back layer; it is not part of the
    /// upstream PressureEqualizer line stream, so it must not occupy a window slot.
    pending_prefix: String,
}

impl PressureEqualizerPass {
    /// The constructor gate (`PressureEqualizer.cpp:56-80`): the pass is
    /// created only when `max_volumetric_extrusion_rate_slope > 0`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        slope: f64,
        segment_length: f64,
        smoothing_external_perimeter_only: bool,
        filament_diameters_mm: &[f64],
        use_relative_e_distances: bool,
        high_precision: bool,
    ) -> Self {
        let slope = slope as f32;
        let per_role = RateSlope {
            positive: slope * 60.0 * 60.0,
            negative: slope * 60.0 * 60.0,
        };
        let mut slopes = [per_role; ROLE_COUNT];
        // Don't regulate the pressure before and after ironing.
        slopes[super::limiter::role_index(ExtrusionRole::Ironing)] = RateSlope {
            positive: 0.0,
            negative: 0.0,
        };
        Self {
            parser: LineParser::new(filament_diameters_mm, use_relative_e_distances),
            slopes,
            smoothing_external_perimeter_only,
            max_segment_length: segment_length as f32,
            use_relative_e_distances,
            high_precision,
            lines: Vec::new(),
            pending: false,
            pending_prefix: String::new(),
        }
    }

    /// `process_layer(LayerResult&&)` (`PressureEqualizer.cpp:174-200`):
    /// append and re-run the limiter over the held-back previous layer
    /// plus this one (a segment may span the layer change), then return
    /// the PREVIOUS layer's rewritten G-code (the first call returns
    /// `None` — a NOP layer result upstream).
    pub(crate) fn process_layer(&mut self, gcode: &str) -> Result<Option<String>, &'static str> {
        let marker = std::str::from_utf8(PART_FAN_MARKER).expect("part-fan marker is ASCII");
        let (prefix, body) = match gcode.strip_prefix(marker) {
            Some(body) => (marker, body),
            None => ("", gcode),
        };
        let next_layer_first_idx = self.lines.len();
        self.process_layer_lines(body)?;
        if !self.pending {
            self.pending = true;
            self.pending_prefix = prefix.to_owned();
            return Ok(None);
        }
        let mut out = std::mem::take(&mut self.pending_prefix);
        out.push_str(&self.emit(next_layer_first_idx));
        self.pending_prefix = prefix.to_owned();
        Ok(Some(out))
    }

    /// The trailing NOP layer result (`DoExport`): emit the held-back layer.
    pub(crate) fn flush(&mut self) -> Result<Option<String>, &'static str> {
        if !self.pending {
            return Ok(None);
        }
        self.pending = false;
        let mut out = std::mem::take(&mut self.pending_prefix);
        out.push_str(&self.emit(self.lines.len()));
        Ok(Some(out))
    }

    fn process_layer_lines(&mut self, gcode: &str) -> Result<(), &'static str> {
        let mut start = 0;
        let bytes = gcode.as_bytes();
        while start < bytes.len() {
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'\n' {
                end += 1;
            }
            let raw = &gcode[start..end];
            // Upstream keeps EMPTY lines through the equalizer as
            // GCODELINETYPE_OTHER (`PressureEqualizer::process_line` only
            // rejects the EXTRUSION_ROLE tag) — a blank line inside a layer
            // template survives to the serialized output.
            let mut line = GCodeLine::default();
            if raw.is_empty() || self.parser.parse_line(raw, &mut line)?.is_some() {
                self.lines.push(line);
            }
            start = end + 1;
        }

        let mut idx_end_current_extrusion = 0;
        while idx_end_current_extrusion < self.lines.len() {
            let idx_begin_current_extrusion = self.lines[idx_end_current_extrusion..]
                .iter()
                .position(|line| line.extruding())
                .map(|offset| idx_end_current_extrusion + offset)
                .unwrap_or(self.lines.len());
            idx_end_current_extrusion = idx_begin_current_extrusion;

            // Extend the extrusion segment over small travel moves.
            idx_end_current_extrusion = self.segment_end(idx_end_current_extrusion);

            // Steamroller: sliding-window rate limiting across the segment.
            for i in idx_begin_current_extrusion..idx_end_current_extrusion {
                let start_idx =
                    idx_begin_current_extrusion.max(i.saturating_sub(MAX_LOOK_BACK_LIMIT));
                adjust_volumetric_rate(
                    &mut self.lines,
                    &self.slopes,
                    self.smoothing_external_perimeter_only,
                    start_idx,
                    i,
                );
            }
            idx_end_current_extrusion += 1;
        }
        Ok(())
    }

    fn segment_end(&self, mut idx_end_current_extrusion: usize) -> usize {
        while idx_end_current_extrusion < self.lines.len() {
            let just_after_end = self.lines[idx_end_current_extrusion..]
                .iter()
                .position(|line| !line.extruding())
                .map(|offset| idx_end_current_extrusion + offset)
                .unwrap_or(self.lines.len());
            idx_end_current_extrusion = just_after_end.saturating_sub(1);
            let continuation = self.advance_segment_beyond_small_gap(idx_end_current_extrusion);
            if continuation > idx_end_current_extrusion {
                idx_end_current_extrusion = continuation;
            } else {
                break;
            }
        }
        idx_end_current_extrusion
    }

    /// `advance_segment_beyond_small_gap` (`PressureEqualizer.cpp:136-152`).
    fn advance_segment_beyond_small_gap(&self, idx_orig: usize) -> usize {
        debug_assert!(self.lines[idx_orig].extruding());
        let mut distance_traveled = 0.0_f64;
        for idx_cur_pos in (idx_orig + 1)..self.lines.len() {
            if self.lines[idx_cur_pos].extruding() {
                return idx_cur_pos;
            }
            distance_traveled += f64::from(self.lines[idx_cur_pos].dist_xy2().sqrt());
            if distance_traveled > MAX_IGNORED_GAP_BETWEEN_EXTRUDING_SEGMENTS {
                return idx_orig;
            }
        }
        idx_orig
    }

    fn emit(&mut self, count: usize) -> String {
        let mut buffer = OutputBuffer::default();
        for line in &mut self.lines[..count] {
            output_gcode_line(
                &mut buffer,
                line,
                self.max_segment_length,
                self.use_relative_e_distances,
                self.high_precision,
            );
        }
        self.lines.drain(..count);
        buffer.finish()
    }
}
