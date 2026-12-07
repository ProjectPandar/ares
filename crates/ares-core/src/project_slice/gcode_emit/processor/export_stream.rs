//! Pass-2 post-processed G-code export loop streaming into [`crate::GCodeSink`]
//! (`GCodeProcessor.cpp:1169-1488`).

use super::estimate::{
    Estimate, elapsed::ProgressElapsedCursor, export_cache::ExportElapsedCursor,
};
use super::export_lines::ExportLines;
use super::material_statistics::MaterialStatistics;
use super::stats::{self, DEFERRED_PLACEHOLDERS};
use super::time::{duration, minutes};
use super::{
    ESTIMATED_PRINTING_TIME_TAG, FIRST_M73_TAG, LAST_M73_TAG, ProcessorConfig,
    TOTAL_LAYER_NUMBER_TAG, is_progress_motion,
};
use crate::{GCodeSink, SliceError};

pub(super) struct StreamPass<'a> {
    pub(super) text: &'a str,
    pub(super) post_process: bool,
    pub(super) line_count: usize,
    pub(super) layer_count: u32,
    pub(super) record_moves: bool,
    pub(super) estimate: &'a Estimate,
    pub(super) materials: &'a MaterialStatistics,
    pub(super) deferred: &'a [String; DEFERRED_PLACEHOLDERS.len()],
    pub(super) prepare_time: f64,
    pub(super) model_time: f64,
}

pub(super) fn emit(
    pass: &StreamPass<'_>,
    config: &ProcessorConfig<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<(usize, Option<Vec<u32>>), SliceError> {
    let limits = config.limits;
    let mut result = ExportLines::new(
        config.settings,
        limits.gcode_flavor,
        limits.bbl_printer,
        pass.record_moves.then_some(pass.line_count),
        sink,
    );
    let emit_progress = pass.post_process && !config.settings.printer.gcode.disable_m73.0;
    let track_progress =
        pass.post_process && (emit_progress || !pass.estimate.stop_times.is_empty());
    let total_minutes = minutes(pass.estimate.total);
    let mut last_progress = (0, total_minutes);
    let mut stop_export = pass.estimate.stop_times.exporter(pass.estimate.total);
    let mut export_cursor = ExportElapsedCursor::default();
    let mut progress_cursor = ProgressElapsedCursor::default();

    for (index, original) in pass.text.split_inclusive('\n').enumerate() {
        // GCodeProcessor.cpp:1794-1803 retains CR/LF for every ordinary line;
        // ExportLines (:1027-1040,1105-1133) and GCodeFileWriter (:867-881) keep them.
        let (raw_line, ending) = if let Some(line) = original.strip_suffix("\r\n") {
            (line, "\r\n")
        } else if let Some(line) = original.strip_suffix('\n') {
            (line, "\n")
        } else {
            (original, "\n")
        };
        let export_elapsed = result
            .has_backtrace()
            .then(|| export_cursor.step(raw_line, &pass.estimate.cache))
            .flatten();
        let progress_snapshot = track_progress
            .then(|| progress_cursor.step(raw_line, &pass.estimate.cache))
            .flatten();
        let material = pass.materials.process(raw_line);
        // GCodeProcessor.cpp:1348–1359 rebuilds matched material lines with LF.
        let (line, ending) = material
            .as_deref()
            .map_or((raw_line, ending), |line| (line, "\n"));
        let expanded = stats::expand(line, pass.deferred);
        let line = expanded.as_ref();
        result.begin(line, export_elapsed)?;
        if line == "; EXECUTABLE_BLOCK_START" {
            result.flush_section()?;
        }
        // The reserved-tag matcher removes LF only (GCodeProcessor.cpp:1276).
        let tag = original.strip_suffix('\n').unwrap_or(original);
        if tag == FIRST_M73_TAG {
            if emit_progress {
                result.append(format!("M73 P0 R{total_minutes}\n"))?;
            }
            if pass.post_process
                && let Some(line) = stop_export.initial(emit_progress)
            {
                result.append(line)?;
            }
            continue;
        }
        if tag == LAST_M73_TAG {
            if emit_progress {
                result.append_parts("M73 P100 R0", "\n", index + 1)?;
            }
            continue;
        }
        if tag == ESTIMATED_PRINTING_TIME_TAG {
            if limits.bbl_printer {
                result.append(format!(
                    "; model printing time: {}; total estimated time: {}\n",
                    duration(pass.model_time),
                    duration(pass.estimate.total),
                ))?;
            } else {
                result.append(format!(
                    "; estimated printing time (normal mode) = {}\n",
                    duration(pass.estimate.total),
                ))?;
            }
            result.append(format!(
                "; estimated first layer printing time (normal mode) = {}\n",
                duration(pass.prepare_time),
            ))?;
            continue;
        }
        if tag == TOTAL_LAYER_NUMBER_TAG {
            result.append_parts(
                &format!("; total layer number: {}", pass.layer_count),
                "\n",
                index + 1,
            )?;
            continue;
        }
        result.append_parts(line, ending, index + 1)?;
        if line == "; EXECUTABLE_BLOCK_END" {
            result.flush_section()?;
        }
        if !is_progress_motion(line) {
            continue;
        }
        let Some(snapshot) = progress_snapshot else {
            continue;
        };
        let elapsed = snapshot.elapsed;
        if emit_progress {
            // Upstream computes `int(100.0f * elapsed_time / machine.time)`
            // (`GCodeProcessor.cpp:1465`): the 100× product stays f32, then
            // the division promotes to f64 against `machine.time` — a `double`
            // (`GCodeProcessor.hpp:544`), matching `estimate.total` in f64.
            // `time_in_minutes(machine.time - elapsed_time)` subtracts the
            // f32 `elapsed_time` from the f64 `machine.time` in f64, then
            // `time_in_minutes` narrows to float (:1013).
            let percent = if pass.estimate.total > 0.0 {
                (f64::from(100.0_f32 * elapsed) / pass.estimate.total) as u64
            } else {
                0
            };
            let remaining = minutes(pass.estimate.total - f64::from(elapsed));
            if last_progress != (percent, remaining) {
                last_progress = (percent, remaining);
                result.append(format!("M73 P{percent} R{remaining}\n"))?;
            }
        }
        if let Some(line) = stop_export.progress(elapsed, snapshot.next, emit_progress) {
            result.append(line)?;
        }
    }
    result.finish()
}
