//! Single-pass fast path for `G0 `/`G1 ` lines in `Estimate::record`.

use super::{
    super::{
        exclusion_volume_check::{ExclusionRecordedMotion, ExclusionVolumePathChecker},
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
    pub(super) printable_area: &'r mut Option<PrintableAreaTracker>,
    pub(super) filaments: &'r mut FilamentChange<'a>,
    pub(super) exclusion: &'r mut ExclusionVolumePathChecker,
    pub(super) g1_line_id: &'r mut usize,
    pub(super) prepare_stage: bool,
    pub(super) allow_pa_fast_bounds: bool,
    pub(super) pa_bounds: &'r mut [f64; 4],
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
    if let Some(comment) = comment
        && UsedFilaments::comment_may_have_tag(comment)
    {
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
    let start_axis_known = ctx.state.axis_position_known;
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
        ctx.exclusion.check_recorded(
            &*ctx.state,
            &*ctx.filaments,
            ExclusionRecordedMotion {
                start: line_start,
                end,
                start_axis_known,
                end_axis_known: ctx.state.axis_position_known,
                source: index + 1,
                move_id: ctx.recorder.move_count(),
                homing: false,
            },
        );
        let has_xy = block.delta[0] != 0.0 || block.delta[1] != 0.0;
        let extruding = !ctx.state.wiping && block.delta[3] > 0.0;
        if extruding || (ctx.used_filaments.tracks_retraction() && block.delta[3] != 0.0) {
            ctx.used_filaments
                .motion(block.delta, false, ctx.state.wiping, ctx.filaments);
            if extruding {
                let filament = ctx.filaments.selection().1;
                if let Some(tracker) = ctx.printable_area.as_mut() {
                    tracker.motion(block.delta, line_start, end, filament);
                }
                record_extruding_pa_bounds(ctx, end, has_xy);
            }
        }
        let seam = associate_linear_seam(ctx.seams, extruding && has_xy, &mut ctx.state.position);
        let eligible = (!block.e_only || ctx.state.wiping) && seam.is_none();
        let vertex = ctx.recorder.next_vertex();
        let rewritten = ctx.recorder.motion(RecordedMotion {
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
        if let Some(z) = rewritten {
            ctx.state.position[2] = z;
            ctx.seams.set_last_vertex_z(z);
        }
    }
    *ctx.g1_line_id = base_id;
    true
}

#[inline]
pub(super) fn record_extruding_pa_bounds(
    ctx: &mut FastLinearContext<'_, '_>,
    end: [f64; 4],
    has_xy: bool,
) {
    if ctx.allow_pa_fast_bounds
        && (!has_xy
            || (end[0] >= ctx.pa_bounds[0]
                && end[0] <= ctx.pa_bounds[2]
                && end[1] >= ctx.pa_bounds[1]
                && end[1] <= ctx.pa_bounds[3]))
    {
        return;
    }
    if ctx.allow_pa_fast_bounds && end[0].is_finite() && end[1].is_finite() {
        ctx.pa_bounds[0] = ctx.pa_bounds[0].min(end[0]);
        ctx.pa_bounds[1] = ctx.pa_bounds[1].min(end[1]);
        ctx.pa_bounds[2] = ctx.pa_bounds[2].max(end[0]);
        ctx.pa_bounds[3] = ctx.pa_bounds[3].max(end[1]);
    }
}
