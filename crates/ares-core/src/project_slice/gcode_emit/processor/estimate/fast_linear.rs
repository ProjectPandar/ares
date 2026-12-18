//! Single-pass fast path for `G0 `/`G1 ` lines in `Estimate::record`.

use super::{
    super::{
        filament_change::FilamentChange,
        motion::MotionState,
        motion_util::scan_linear_line,
        moves::{MoveRecorder, RecordedMotion},
        used_filaments::UsedFilaments,
    },
    Metadata, SeamDetector, Timing,
    commands::associate_linear_seam,
};
use crate::gcode_processor::printable_area::PrintableAreaTracker;

pub(super) struct FastLinearContext<'r, 'a> {
    pub(super) state: &'r mut MotionState,
    pub(super) recorder: &'r mut MoveRecorder<'a>,
    pub(super) timing: &'r mut Timing,
    pub(super) seams: &'r mut SeamDetector,
    pub(super) used_filaments: &'r mut UsedFilaments<'a>,
    pub(super) printable_area: &'r mut PrintableAreaTracker,
    pub(super) filaments: &'r mut FilamentChange<'a>,
    pub(super) g1_line_id: &'r mut usize,
    pub(super) saw_motion_command: &'r mut bool,
    pub(super) prepare_stage: bool,
}

#[inline]
pub(super) fn try_record<'a>(
    index: usize,
    line: &str,
    ctx: &mut FastLinearContext<'_, 'a>,
) -> bool {
    let bytes = line.as_bytes();
    if bytes.len() < 3
        || bytes[0] != b'G'
        || (bytes[1] != b'1' && bytes[1] != b'0')
        || (bytes[2] != b' ' && bytes[2] != b'\t')
    {
        return false;
    }
    let precise = ctx.state.gcode_flavor == crate::GCodeFlavor::Klipper;
    let (words, comment) = scan_linear_line(line, precise);
    if let Some(comment) = comment {
        ctx.used_filaments
            .comment_tags(comment, ctx.filaments.selection().1);
    }
    let line_start = [
        ctx.state.position[0],
        ctx.state.position[1],
        ctx.state.position[2],
        ctx.state.e_position,
    ];
    ctx.recorder.machine(ctx.state);
    let first_layer = ctx.recorder.is_first_layer();
    ctx.filaments.observe_non_tool_line(line);
    let motion_block = ctx.state.linear_motion(words);
    if words.f.is_some() {
        ctx.recorder.set_feedrate(ctx.state.feedrate, false);
    }
    let base_id = *ctx.g1_line_id + 1;
    if let Some(block) = motion_block {
        let end = [
            ctx.state.position[0],
            ctx.state.position[1],
            ctx.state.position[2],
            ctx.state.e_position,
        ];
        ctx.used_filaments
            .motion(block.delta, false, ctx.state.wiping, ctx.filaments);
        ctx.printable_area.motion(
            block.delta,
            end,
            ctx.state.wiping,
            ctx.filaments.selection().1,
        );
        let extruding = !ctx.state.wiping
            && block.delta[3] > 0.0
            && (block.delta[0] != 0.0 || block.delta[1] != 0.0);
        let seam = associate_linear_seam(ctx.seams, extruding, &mut ctx.state.position);
        let eligible = (!block.e_only || ctx.state.wiping) && seam.is_none();
        let vertex = ctx.recorder.next_vertex();
        ctx.recorder.motion(RecordedMotion {
            source: index + 1,
            start: line_start,
            end,
            wiping: ctx.state.wiping,
            linear: true,
            seam,
        });
        ctx.recorder.queue_block(vertex);
        ctx.timing.push(
            &block,
            Metadata {
                id: base_id,
                remaining: 0,
                prepare: ctx.prepare_stage,
                first_layer,
                eligible,
            },
            ctx.recorder,
        );
    }
    *ctx.g1_line_id = base_id;
    *ctx.saw_motion_command = true;
    true
}
