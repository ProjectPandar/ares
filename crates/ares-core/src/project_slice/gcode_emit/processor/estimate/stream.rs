//! Byte-chunk streaming wrapper over [`EstimateSession`] and [`MoveRecorder`].
//!
//! Feeds complete lines matching `str::lines()` across arbitrary chunk
//! boundaries. When `!record_moves`, starts in [`RecordMode::StatsOnly`] and
//! aborts streaming if a custom tag (`COLOR_CHANGE`/`PAUSE_PRINT`/`CUSTOM_GCODE`)
//! appears, so the caller falls back cleanly to [`RecordMode::CacheOnly`].

use super::session::EstimateSession;
use crate::project_slice::gcode_emit::processor::ProcessorConfig;
use crate::project_slice::gcode_emit::processor::moves::tags::has_custom_tag;
use crate::project_slice::gcode_emit::processor::moves::{MoveRecorder, RecordMode};

struct ActiveStream<'a> {
    session: EstimateSession<'a>,
    recorder: MoveRecorder<'a>,
    line_carry: Vec<u8>,
    check_custom_tags: bool,
    bbl_printer: bool,
}

pub(in crate::project_slice::gcode_emit) struct StreamEstimate<'a> {
    active: Option<ActiveStream<'a>>,
}

impl<'a> StreamEstimate<'a> {
    pub(in crate::project_slice::gcode_emit) fn new(
        machine_load_filament_time: f64,
        config: &'a ProcessorConfig<'a>,
    ) -> Self {
        let record_moves = config.record_moves || config.pre_heating;
        let mode = if record_moves {
            RecordMode::Full
        } else {
            RecordMode::StatsOnly
        };
        Self {
            active: Some(ActiveStream {
                session: EstimateSession::new(machine_load_filament_time, config),
                recorder: MoveRecorder::new(config, mode),
                line_carry: Vec::new(),
                check_custom_tags: !record_moves,
                bbl_printer: config.limits.bbl_printer,
            }),
        }
    }

    pub(in crate::project_slice::gcode_emit) fn push_bytes(&mut self, bytes: &[u8]) {
        let Some(stream) = self.active.as_mut() else {
            return;
        };
        if !push_bytes_inner(stream, bytes) {
            self.active = None;
        }
    }

    pub(in crate::project_slice::gcode_emit) fn finish(
        self,
    ) -> Option<super::super::PrecomputedPass1<'a>> {
        let mut stream = self.active?;
        if !stream.line_carry.is_empty() {
            let carry = std::mem::take(&mut stream.line_carry);
            if !feed_raw_line(&mut stream, &carry) {
                return None;
            }
        }
        let estimate = stream.session.finish(&mut stream.recorder);
        Some(super::super::PrecomputedPass1(estimate, stream.recorder))
    }
}

fn push_bytes_inner(stream: &mut ActiveStream<'_>, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    let mut cursor = 0;
    if !stream.line_carry.is_empty() {
        let Some(pos) = bytes.iter().position(|&b| b == b'\n') else {
            stream.line_carry.extend_from_slice(bytes);
            return true;
        };
        stream.line_carry.extend_from_slice(&bytes[..pos]);
        let carry = std::mem::take(&mut stream.line_carry);
        let ok = feed_raw_line(stream, &carry);
        stream.line_carry = carry;
        stream.line_carry.clear();
        if !ok {
            return false;
        }
        cursor = pos + 1;
    }
    while let Some(rel) = bytes[cursor..].iter().position(|&b| b == b'\n') {
        let end = cursor + rel;
        if !feed_raw_line(stream, &bytes[cursor..end]) {
            return false;
        }
        cursor = end + 1;
    }
    if cursor < bytes.len() {
        stream.line_carry.extend_from_slice(&bytes[cursor..]);
    }
    true
}

fn feed_raw_line<'a>(stream: &mut ActiveStream<'a>, raw: &[u8]) -> bool {
    let trimmed = raw.strip_suffix(b"\r").unwrap_or(raw);
    let line = std::str::from_utf8(trimmed).expect("generated G-code is UTF-8");
    if stream.check_custom_tags && has_custom_tag(line, stream.bbl_printer) {
        return false;
    }
    stream.session.push_line(line, &mut stream.recorder, None);
    true
}
