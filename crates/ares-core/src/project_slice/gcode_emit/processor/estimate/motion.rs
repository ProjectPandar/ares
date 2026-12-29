//! Motion-line accounting helper for [`EstimateSession`].

use super::commands::classify_motion_seams;
use super::session::EstimateSession;
use super::timing::Metadata;
use crate::project_slice::gcode_emit::processor::arc_accounting::arc_internal_g1_lines;
use crate::project_slice::gcode_emit::processor::exclusion_volume_check::ExclusionRecordedMotion;
use crate::project_slice::gcode_emit::processor::motion_util::{command_word, is_command, word};
use crate::project_slice::gcode_emit::processor::moves::{MoveRecorder, RecordedMotion};

impl<'a> EstimateSession<'a> {
    pub(super) fn push_motion_line(
        &mut self,
        (index, first_layer): (usize, bool),
        code: &str,
        line_start: [f64; 4],
        recorder: &mut MoveRecorder<'a>,
    ) {
        let command = command_word(code);
        let is_vg1 = is_command(command, "VG1");
        if is_vg1 {
            self.g1_line_id += 1;
        }
        let virtual_block = is_vg1.then(|| self.state.virtual_motion(code)).flatten();
        if is_vg1 && word(code, 'F').is_some() {
            recorder.set_feedrate(self.state.feedrate, false);
        }
        if is_vg1 && virtual_block.is_none() {
            return;
        }
        if let Some(block) = virtual_block {
            self.used_filaments
                .motion(block.delta, true, self.state.wiping, &self.filaments);
            recorder.queue_virtual();
            self.timing.push(
                &block,
                Metadata {
                    id: self.g1_line_id,
                    remaining: 0,
                    prepare: self.prepare_stage,
                    first_layer,
                    eligible: false,
                },
                recorder,
            );
            return;
        }
        let arc = is_command(command, "G2") || is_command(command, "G3");
        let arc_admitted =
            arc && crate::project_slice::gcode_emit::processor::motion::arc::admits(code);
        let arc_internal = arc_admitted.then(|| arc_internal_g1_lines(code, command, &self.state));
        let arc_start = self.state.position;
        let start_axis_known = self.state.axis_position_known;
        self.state.motions_indexed(code, &mut self.motion_blocks);
        if is_command(command, "G92") && word(code, 'Z').is_some() {
            recorder.record_g92_belt_z_origin(self.state.origin[2]);
        }
        for motion in &self.motion_blocks {
            self.used_filaments.motion(
                motion.block.delta,
                false,
                self.state.wiping,
                &self.filaments,
            );
        }
        classify_motion_seams(
            (command, arc_start),
            &mut self.seams,
            &self.motion_blocks,
            &mut self.state,
            (&mut self.seam_vertices, &mut self.cache_eligible),
        );
        let end_axis_known = self.state.axis_known_after(arc, start_axis_known);
        let is_retract = is_command(command, "G10") || is_command(command, "G11");
        let is_restore_move = self.state.gcode_flavor == crate::options::GCodeFlavor::Klipper
            && crate::project_slice::gcode_emit::processor::motion::klipper_restore_move(
                code,
                &self.state.klipper_states,
            );
        if is_retract || ((!arc || arc_admitted) && word(code, 'F').is_some()) {
            recorder.set_feedrate(self.state.feedrate, arc);
        }
        let axis_home = is_command(command, "G0") || is_command(command, "G1");
        let is_homing = is_command(command, "G28");
        let base_id = self.g1_line_id
            + usize::from(axis_home || is_homing || arc_admitted || is_restore_move);
        let mut start = line_start;
        let last_segment = self.motion_blocks.len().saturating_sub(1);
        let mut rewritten = None;
        for (segment, motion) in self.motion_blocks.iter().enumerate() {
            if let Some(tracker) = self.printable_area.as_mut()
                && !self.state.wiping
                && motion.block.delta[3] > 0.0
            {
                tracker.motion(
                    motion.block.delta,
                    start,
                    motion.end,
                    self.filaments.selection().1,
                );
            }
            if is_restore_move {
                recorder.set_feedrate(motion.block.speed, false);
            }
            let vertex = recorder.next_vertex();
            self.exclusion.check_recorded(
                &self.state,
                &self.filaments,
                ExclusionRecordedMotion {
                    start,
                    end: motion.end,
                    start_axis_known,
                    end_axis_known,
                    source: index + 1,
                    move_id: recorder.move_count(),
                    homing: is_homing,
                },
            );
            let motion_rewrite = recorder.motion(RecordedMotion {
                source: index + 1,
                start,
                end: motion.end,
                wiping: self.state.wiping,
                linear: !arc,
                seam: self.seam_vertices.get(segment).copied().flatten(),
            });
            rewritten = (segment == last_segment)
                .then_some(motion_rewrite)
                .flatten();
            recorder.queue_block(vertex);
            let motion_id = motion.index * usize::from(arc);
            self.timing.push(
                &motion.block,
                Metadata {
                    id: base_id + motion_id,
                    remaining: arc_internal.map_or(0, |internal| internal - motion.index),
                    prepare: self.prepare_stage,
                    first_layer,
                    eligible: self.cache_eligible[segment],
                },
                recorder,
            );
            start = motion.end;
        }
        if is_restore_move {
            recorder.set_feedrate(self.state.feedrate, false);
        }
        if let Some(z) = rewritten {
            self.state.position[2] = z;
            self.seams.set_last_vertex_z(z);
        }
        self.g1_line_id = base_id + arc_internal.unwrap_or(0);
    }
}
