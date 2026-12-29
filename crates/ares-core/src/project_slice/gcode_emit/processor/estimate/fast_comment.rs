//! Fast path for pure `;` comment lines and single-argument `M204 S<accel>`
//! lines in `Estimate::record`.

use super::{
    super::{
        filament_change::FilamentChange,
        motion::MotionState,
        motion_util::clamp,
        moves::{MoveRecorder, tags::ParsedLine},
        used_filaments::UsedFilaments,
    },
    SeamDetector, Timing,
};
use crate::GCodeFlavor;
use crate::gcode_processor::printable_area::PrintableAreaTracker;

pub(super) struct FastNonMotionContext<'r, 'a> {
    pub(super) state: &'r mut MotionState,
    pub(super) recorder: &'r mut MoveRecorder<'a>,
    pub(super) timing: &'r mut Timing,
    pub(super) seams: &'r mut SeamDetector,
    pub(super) used_filaments: &'r mut UsedFilaments<'a>,
    pub(super) printable_area: &'r mut Option<PrintableAreaTracker>,
    pub(super) filaments: &'r mut FilamentChange<'a>,
    pub(super) g1_line_id: usize,
    pub(super) bbl_printer: bool,
    pub(super) manual_filament_change: bool,
    pub(super) prepare_stage: &'r mut bool,
    pub(super) skip_end_gcode_delays: &'r mut bool,
    pub(super) pa_bounds: &'r mut [f64; 4],
}

#[inline]
pub(super) fn try_record(index: usize, line: &str, ctx: &mut FastNonMotionContext<'_, '_>) -> bool {
    let bytes = line.as_bytes();
    if bytes.first() == Some(&b';') {
        if bytes.get(1).is_some_and(|&c| c == b'V' || c == b'v')
            || (ctx.manual_filament_change && line.starts_with("; MANUAL_TOOL_CHANGE "))
        {
            return false;
        }
        if matches!(bytes.get(1..3), Some(b" F" | b" s" | b" Z" | b"TY")) {
            *ctx.pa_bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
        }
        ctx.seams.role(line, ctx.bbl_printer);
        let comment = &line[1..];
        if UsedFilaments::comment_may_have_tag(comment) {
            ctx.used_filaments
                .comment_tags(comment, ctx.filaments.selection().1);
        }
        if let Some(tracker) = ctx.printable_area.as_mut() {
            tracker.tag(line, ctx.bbl_printer);
        }
        let parsed = ParsedLine::new(line, ctx.bbl_printer);
        if let Some(wiping) = parsed.wiping {
            ctx.state.set_wiping(wiping);
        }
        if let Some(role) = role_tag(line, ctx.bbl_printer) {
            *ctx.prepare_stage = role == "Custom" && ctx.g1_line_id == 0;
        } else if line.trim() == "; MACHINE_END_GCODE_START" {
            *ctx.skip_end_gcode_delays = true;
        }
        let line_start = [
            ctx.state.position[0],
            ctx.state.position[1],
            ctx.state.position[2],
            ctx.state.e_position,
        ];
        ctx.recorder.machine(ctx.state);
        ctx.recorder
            .line(index + 1, parsed, ctx.g1_line_id, line_start);
        if let Some(kind) = parsed
            .custom
            .and_then(|tag| tag.time_kind(ctx.filaments.current_filament()))
        {
            ctx.timing
                .custom(ctx.g1_line_id, kind, ctx.state.klipper, ctx.recorder);
        }
        if matches!(
            parsed.custom,
            Some(super::super::moves::tags::CustomTag::ColorChange { filament, .. })
                if filament == ctx.filaments.selection().1
        ) {
            ctx.used_filaments.flush_color_change_cache();
        }
        return true;
    }

    if ctx.state.gcode_flavor != GCodeFlavor::Klipper && bytes.starts_with(b"M204 S") {
        let num = bytes[6..].strip_suffix(b"\r").unwrap_or(&bytes[6..]);
        if !num.is_empty()
            && num
                .iter()
                .all(|&b| b.is_ascii_digit() || b == b'.' || b == b'-')
            && let Some(raw_val) =
                crate::project_slice::gcode_emit::emit_helpers::parse_f64_fast(num, false)
        {
            let val = f64::from(raw_val as f32);
            ctx.recorder.machine(ctx.state);
            ctx.state.acceleration = clamp(val, ctx.state.max_print_acceleration);
            ctx.state.travel_acceleration = clamp(val, ctx.state.max_travel_acceleration);
            return true;
        }
    }
    false
}

pub(super) fn role_tag(line: &str, bbl_printer: bool) -> Option<&str> {
    let trimmed = line.trim();
    if bbl_printer {
        trimmed.strip_prefix("; FEATURE: ")
    } else {
        trimmed.strip_prefix(";TYPE:")
    }
}
