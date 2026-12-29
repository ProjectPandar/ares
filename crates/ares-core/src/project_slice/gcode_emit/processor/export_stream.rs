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
    TOTAL_LAYER_NUMBER_TAG,
};
use crate::{GCodeSink, SliceError};

impl ProcessorConfig<'_> {
    fn nonfinite_error(&self) -> SliceError {
        SliceError::nonfinite_feedrate(self.settings, self.limits.plate_index)
    }
}

pub(super) struct StreamPass<'a> {
    pub(super) text: &'a str,
    pub(super) post_process: bool,
    pub(super) line_count: usize,
    pub(super) layer_count: u32,
    pub(super) record_moves: bool,
    pub(super) estimate: &'a Estimate,
    pub(super) materials: &'a MaterialStatistics,
    pub(super) deferred: &'a [String; DEFERRED_PLACEHOLDERS.len()],
    pub(super) first_layer_time: f64,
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
    let nonfinite = config.nonfinite_error();
    let total_minutes = minutes(pass.estimate.total).map_err(|()| nonfinite.clone())?;
    let mut last_progress = (0, total_minutes);
    let mut stop_export = pass
        .estimate
        .stop_times
        .exporter(pass.estimate.total, nonfinite.clone())?;
    let mut export_cursor = ExportElapsedCursor::default();
    let mut progress_cursor = ProgressElapsedCursor::default();

    let has_backtrace = result.has_backtrace();
    let text_bytes = pass.text.as_bytes();
    let mut pending_batch: Option<(usize, usize)> = None;
    macro_rules! flush_batch {
        () => {
            if let Some((start, end)) = pending_batch.take() {
                result.write_direct_batch(&text_bytes[start..end])?;
            }
        };
    }

    let text_has_at = pass.text.contains('@');
    let mut pos = 0usize;
    let mut index = 0usize;
    while pos < text_bytes.len() {
        let line_start = pos;
        let line_end = pass.text[line_start..]
            .find('\n')
            .map_or(text_bytes.len(), |off| line_start + off + 1);
        pos = line_end;
        let source_line = index + 1;
        index = source_line;
        let bytes = &text_bytes[line_start..line_end];
        let clean_lf =
            bytes.len() >= 2 && bytes[bytes.len() - 1] == b'\n' && bytes[bytes.len() - 2] != b'\r';
        let no_at = !text_has_at || !pass.text[line_start..line_end].contains('@');
        if !has_backtrace && clean_lf && no_at {
            match bytes {
                [b'M' | b'T', ..] | [b'G', b'9', b'2', b' ', ..] => {
                    result.record_direct_single_line(source_line);
                    match &mut pending_batch {
                        Some((_, end)) => *end = line_end,
                        None => pending_batch = Some((line_start, line_end)),
                    }
                    continue;
                }
                [b';', rest @ ..]
                    if !rest.starts_with(b"_")
                        && !rest.starts_with(b" f")
                        && !rest.starts_with(b" t")
                        && !rest.starts_with(b" E") =>
                {
                    result.record_direct_single_line(source_line);
                    match &mut pending_batch {
                        Some((_, end)) => *end = line_end,
                        None => pending_batch = Some((line_start, line_end)),
                    }
                    continue;
                }
                _ => {}
            }
        }
        let is_fast_linear = bytes.len() >= 3
            && bytes[0] == b'G'
            && (bytes[1] == b'1' || bytes[1] == b'0')
            && (bytes[2] == b' ' || bytes[2] == b'\t')
            && no_at;
        let is_fast_arc = !has_backtrace
            && clean_lf
            && no_at
            && bytes.len() >= 3
            && bytes[0] == b'G'
            && (bytes[1] == b'2' || bytes[1] == b'3')
            && (bytes[2] == b' ' || bytes[2] == b'\t');
        let progress_snapshot = if is_fast_linear {
            let export_elapsed = has_backtrace
                .then(|| export_cursor.step_linear(&pass.estimate.cache))
                .flatten();
            let snapshot = track_progress
                .then(|| progress_cursor.step_linear(&pass.estimate.cache))
                .flatten();
            if !has_backtrace && bytes.last() == Some(&b'\n') {
                result.record_direct_single_line(source_line);
                match &mut pending_batch {
                    Some((_, end)) => *end = line_end,
                    None => pending_batch = Some((line_start, line_end)),
                }
            } else {
                flush_batch!();
                let original = &pass.text[line_start..line_end];
                let (raw_line, ending) = strip_line_ending(original);
                result.begin_linear(export_elapsed)?;
                result.append_parts(raw_line, ending, source_line)?;
            }
            snapshot
        } else if is_fast_arc {
            let snapshot = track_progress
                .then(|| progress_cursor.step_arc(&pass.estimate.cache))
                .flatten();
            result.record_direct_single_line(source_line);
            match &mut pending_batch {
                Some((_, end)) => *end = line_end,
                None => pending_batch = Some((line_start, line_end)),
            }
            snapshot
        } else {
            flush_batch!();
            let original = &pass.text[line_start..line_end];
            let (raw_line, ending) = strip_line_ending(original);
            let export_elapsed = has_backtrace
                .then(|| export_cursor.step(raw_line, &pass.estimate.cache))
                .flatten();
            let snapshot = track_progress
                .then(|| progress_cursor.step(raw_line, &pass.estimate.cache))
                .flatten();
            let material = raw_line
                .starts_with(';')
                .then(|| pass.materials.process(raw_line))
                .flatten();
            let (line, ending) = material
                .as_deref()
                .map_or((raw_line, ending), |line| (line, "\n"));
            let expanded = stats::expand(line, pass.deferred);
            let line = expanded.as_ref();
            result.begin(line, export_elapsed)?;
            if line == "; EXECUTABLE_BLOCK_START" {
                result.flush_section()?;
            }
            let tag = original.strip_suffix('\n').unwrap_or(original);
            if emit_reserved_tag(
                (tag, source_line),
                pass,
                (emit_progress, limits.bbl_printer, total_minutes),
                &mut result,
                &mut stop_export,
            )? {
                continue;
            }
            result.append_parts(line, ending, source_line)?;
            if line == "; EXECUTABLE_BLOCK_END" {
                result.flush_section()?;
            }
            if !is_progress_motion(line) {
                continue;
            }
            snapshot
        };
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
            let percent_value = (pass.estimate.total > 0.0)
                .then(|| f64::from(100.0_f32 * elapsed) / pass.estimate.total);
            let percent = match percent_value {
                None => 0,
                Some(value) if value.is_finite() => value as i64,
                Some(_) => i64::from(i32::MIN),
            };
            let remaining = minutes(pass.estimate.total - f64::from(elapsed))
                .map_err(|()| nonfinite.clone())?;
            if last_progress != (percent, remaining) {
                last_progress = (percent, remaining);
                flush_batch!();
                result.append(format!("M73 P{percent} R{remaining}\n"))?;
            }
        }
        if let Some(line) = stop_export.progress(elapsed, snapshot.next, emit_progress)? {
            flush_batch!();
            result.append(line)?;
        }
    }
    flush_batch!();
    result.finish()
}

#[inline]
fn strip_line_ending(original: &str) -> (&str, &'static str) {
    if let Some(line) = original.strip_suffix("\r\n") {
        (line, "\r\n")
    } else if let Some(line) = original.strip_suffix('\n') {
        (line, "\n")
    } else {
        (original, "\n")
    }
}

fn emit_reserved_tag(
    (tag, source_line): (&str, usize),
    pass: &StreamPass<'_>,
    (emit_progress, bbl_printer, total_minutes): (bool, bool, i64),
    result: &mut ExportLines<'_, '_>,
    stop_export: &mut super::stop_times::StopExport<'_>,
) -> Result<bool, SliceError> {
    if tag == FIRST_M73_TAG {
        if emit_progress {
            result.append(format!("M73 P0 R{total_minutes}\n"))?;
        }
        if pass.post_process
            && let Some(line) = stop_export.initial(emit_progress)?
        {
            result.append(line)?;
        }
        return Ok(true);
    }
    if tag == LAST_M73_TAG {
        if emit_progress {
            result.append_parts("M73 P100 R0", "\n", source_line)?;
        }
        return Ok(true);
    }
    if tag == ESTIMATED_PRINTING_TIME_TAG {
        let header = if bbl_printer {
            format!(
                "; model printing time: {}; total estimated time: {}\n",
                duration(pass.model_time),
                duration(pass.estimate.total),
            )
        } else {
            format!(
                "; estimated printing time (normal mode) = {}\n",
                duration(pass.estimate.total),
            )
        };
        result.append(header)?;
        result.append(format!(
            "; estimated first layer printing time (normal mode) = {}\n",
            duration(pass.first_layer_time),
        ))?;
        return Ok(true);
    }
    if tag == TOTAL_LAYER_NUMBER_TAG {
        result.append_parts(
            &format!("; total layer number: {}", pass.layer_count),
            "\n",
            source_line,
        )?;
        return Ok(true);
    }
    Ok(false)
}

fn is_progress_motion(line: &str) -> bool {
    let code = line.split(';').next().unwrap_or_default().trim();
    matches!(
        super::motion_util::command_word(code),
        "G0" | "G1" | "G2" | "G3"
    )
}
