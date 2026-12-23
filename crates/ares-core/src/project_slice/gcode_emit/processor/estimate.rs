//! `GCodeProcessor` motion accounting and exported progress-time lookup.

mod commands;
mod custom_time;
pub(super) mod elapsed;
use commands::{classify_motion_seams, synchronizes_planner};
pub(super) mod export_cache;
mod fast_arc;
mod fast_comment;
mod fast_linear;
pub(super) mod options_z;
mod seam;
mod timing;
use seam::SeamDetector;
use timing::{Metadata, Timing};

use super::arc_accounting::arc_internal_g1_lines;
use super::delays::command_delay;
use super::elegoo;
use super::exclusion_volume_check::{ExclusionRecordedMotion, ExclusionVolumePathChecker};
use super::filament_change::FilamentChange;
use super::motion::MotionState;
use super::motion_util::{command_word, is_command, word};
use super::moves::tags::ParsedLine;
use super::moves::{MoveRecorder, RecordedMotion};
use super::schedule::{DelayTarget, PendingDelay};
use super::stop_times::StopTimes;
use super::used_filaments::UsedFilaments;
use super::{ProcessorConfig, is_progress_motion};
use crate::gcode_processor::printable_area::PrintableAreaTracker;

pub(super) struct Estimate {
    pub(super) line_count: usize,
    pub(super) total: f64,
    pub(super) prepare: f64,
    pub(super) initial_layer_time: f32,
    highest_bed_temperature: i32,
    pub(super) custom_gcode_times: Vec<crate::gcode_processor::CustomGCodeTime>,
    pub(super) stop_times: StopTimes,
    pub(super) print_statistics: crate::PrintEstimatedStatistics,
    pub(super) printable_area: PrintableAreaTracker,
    pub(super) cache: Vec<export_cache::Entry>,
    pub(super) exclusion: ExclusionVolumePathChecker,
}
impl Estimate {
    pub(super) fn bed_temperature_too_high(&self, settings: &crate::ProjectSettings) -> bool {
        commands::bed_temperature_too_high(
            self.highest_bed_temperature,
            &self.print_statistics.total_volumes_per_extruder,
            settings,
        )
    }

    pub(super) fn timelapse_warning_code(&self, settings: &crate::ProjectSettings) -> u8 {
        commands::timelapse_warning_code(settings)
    }

    /// Runs the time estimate and feeds `recorder` in the same pass.
    pub(super) fn record<'a>(
        lines: impl IntoIterator<Item = &'a str>,
        machine_load_filament_time: f64,
        config: &'a ProcessorConfig<'_>,
        recorder: &mut MoveRecorder<'a>,
    ) -> Self {
        let limits = config.limits;
        let mut timing = Timing::new(limits.gcode_flavor);
        let mut state = MotionState::with_limits(limits, config.retraction.clone());
        let mut prepare_stage = false;
        let mut skip_end_gcode_delays = false;
        let mut saw_motion_command = false;
        let mut measure_g29_time = false;
        let mut g29_time_added = false;
        let mut filaments = FilamentChange::new(config, machine_load_filament_time);
        let mut exclusion = ExclusionVolumePathChecker::configure(config.settings);
        let mut used_filaments = UsedFilaments::new(config);
        let elegoo =
            elegoo::Model::from_printer_model(&config.settings.printer.remaining.printer_model.0);
        let filament_count = config.settings.filament.gcode.filament_diameter.0.len();
        // GCode.cpp's fresh export processor keeps its default XY offset zero.
        let mut printable_area = PrintableAreaTracker::new(config.settings, [0.0; 2]);
        let mut g1_line_id = 0;
        let mut seams = SeamDetector::new(config.detect_layer_based_on_tag);
        let mut motion_blocks = Vec::new();
        let mut seam_vertices = Vec::new();
        let mut cache_eligible = Vec::new();
        let mut highest_bed_temperature = 0;
        let mut line_count = 0usize;
        let allow_pa_fast_bounds = !config.settings.printer.remaining.belt_printer.0;
        let manual_filament_change = config.settings.printer.gcode.manual_filament_change.0;
        let mut pa_bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for (index, line) in lines.into_iter().enumerate() {
            line_count = index + 1;
            let mut fast_ctx = fast_linear::FastLinearContext {
                state: &mut state,
                recorder,
                timing: &mut timing,
                seams: &mut seams,
                used_filaments: &mut used_filaments,
                printable_area: &mut printable_area,
                filaments: &mut filaments,
                exclusion: &mut exclusion,
                g1_line_id: &mut g1_line_id,
                saw_motion_command: &mut saw_motion_command,
                prepare_stage,
                allow_pa_fast_bounds,
                pa_bounds: &mut pa_bounds,
            };
            if fast_linear::try_record(index, line, &mut fast_ctx)
                || fast_arc::try_record(index, line, &mut fast_ctx)
            {
                continue;
            }
            if fast_comment::try_record(
                index,
                line,
                &mut fast_comment::FastNonMotionContext {
                    state: &mut state,
                    recorder,
                    timing: &mut timing,
                    seams: &mut seams,
                    used_filaments: &mut used_filaments,
                    printable_area: &mut printable_area,
                    filaments: &mut filaments,
                    g1_line_id,
                    saw_motion_command,
                    bbl_printer: limits.bbl_printer,
                    manual_filament_change,
                    prepare_stage: &mut prepare_stage,
                    skip_end_gcode_delays: &mut skip_end_gcode_delays,
                    pa_bounds: &mut pa_bounds,
                },
            ) {
                continue;
            }
            pa_bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            seams.role(line);
            used_filaments.tags(line, filaments.selection().1);
            printable_area.tag(line, limits.bbl_printer);
            let parsed = ParsedLine::new(line, limits.bbl_printer);
            if let Some(wiping) = parsed.wiping {
                state.set_wiping(wiping);
            }
            match line.trim() {
                "; FEATURE: Custom" | ";TYPE:Custom" => prepare_stage = !saw_motion_command,
                line if line.starts_with("; FEATURE:") || line.starts_with(";TYPE:") => {
                    prepare_stage = false
                }
                _ => {}
            }
            if line.trim() == "; MACHINE_END_GCODE_START" {
                skip_end_gcode_delays = true;
            }
            let code = super::virtual_motion::command(line)
                .unwrap_or_else(|| line.split(';').next().unwrap_or_default().trim());
            // GCodeProcessor.cpp:6719–6742: record M140/M190's greatest S value.
            if matches!(code.split_ascii_whitespace().next(), Some("M140" | "M190"))
                && let Some(temperature) = word(code, 'S')
            {
                highest_bed_temperature = highest_bed_temperature.max(temperature as i32);
            }
            let line_start = [
                state.position[0],
                state.position[1],
                state.position[2],
                state.e_position,
            ];
            recorder.machine(&state);
            recorder.line(index + 1, parsed, g1_line_id, line_start);
            let first_layer = recorder.is_first_layer();
            if let Some(kind) = parsed
                .custom
                .and_then(|tag| tag.time_kind(filaments.current_filament()))
            {
                timing.custom(g1_line_id, kind, state.klipper, recorder);
            }
            if command_word(code) == "M622" && word(code, 'J').unwrap_or(0.0).round() == 1.0 {
                measure_g29_time = true;
            } else if command_word(code) == "M623" {
                measure_g29_time = false;
            }
            let is_g29 = command_word(code) == "G29";
            // `GCodeProcessor::process_G29` (`GCodeProcessor.cpp:6388-6397`): only the first G29
            // passing `!s_IsBBLPrinter || m_measure_g29_time` adds time and synchronizes; the
            // `m_g29_time_added` latch is reset per processor run (`:3829`). Exact dispatch
            // (`:2851`) means `G290`/`G29.1` never reach process_G29.
            let g29_adds_time =
                is_g29 && (!limits.bbl_printer || measure_g29_time) && !g29_time_added;
            g29_time_added |= g29_adds_time;
            let delay = match is_g29 {
                true if !g29_adds_time => None,
                _ => command_delay(code),
            };
            if synchronizes_planner(
                code,
                g29_adds_time,
                limits.gcode_flavor,
                skip_end_gcode_delays,
            ) {
                timing.flush(
                    state.klipper,
                    delay.map(|seconds| PendingDelay {
                        target: DelayTarget::Any,
                        seconds: seconds as f32,
                    }),
                    recorder,
                );
            }
            let previous_selection = filaments.selection();
            let initialized = filaments.initialized();
            let purge = elegoo.and_then(|model| {
                model.purge(code, filament_count, [line_start[0], line_start[1]])
            });
            let change = if let Some(purge) = &purge {
                recorder.elegoo_purge_temperature(
                    filaments.physical_for(purge.filament),
                    purge.temperature,
                );
                filaments.elegoo_purge(purge.filament, purge.seconds)
            } else {
                filaments.command(code, line)
            };
            state.active_extruder = usize::try_from(filaments.extruder_id()).unwrap_or(0);
            if change.is_some() && initialized {
                used_filaments.tool_change(previous_selection.0, previous_selection.1);
            }
            if let Some(purge) = &purge {
                used_filaments.elegoo_purge(
                    filaments.physical_for(purge.filament),
                    initialized.then_some(previous_selection.1),
                    purge,
                );
            }
            if let Some((filament, extra_time)) = change {
                let vertex = recorder.next_vertex();
                recorder.tool_change(index + 1, filament, line_start);
                recorder.queue_block(vertex);
                timing.push(
                    &commands::tool_change_block(state.klipper),
                    Metadata {
                        id: g1_line_id,
                        remaining: 0,
                        prepare: prepare_stage,
                        first_layer,
                        eligible: false,
                    },
                    recorder,
                );
                timing.flush(
                    state.klipper,
                    Some(PendingDelay {
                        target: DelayTarget::ToolChange,
                        seconds: extra_time,
                    }),
                    recorder,
                );
            }
            let command = command_word(code);
            let is_vg1 = command == "VG1";
            if is_vg1 {
                // `process_VG1` advances G1 identity even for no displacement;
                // it queues a default move_id=0 block and never stores a vertex.
                g1_line_id += 1;
                saw_motion_command = true;
            }
            let virtual_block = is_vg1.then(|| state.virtual_motion(code)).flatten();
            if is_vg1 && word(code, 'F').is_some() {
                recorder.set_feedrate(state.feedrate, false);
            }
            if is_vg1 && virtual_block.is_none() {
                continue;
            }
            if let Some(block) = virtual_block {
                used_filaments.motion(block.delta, true, state.wiping, &filaments);
                recorder.queue_virtual();
                timing.push(
                    &block,
                    Metadata {
                        id: g1_line_id,
                        remaining: 0,
                        prepare: prepare_stage,
                        first_layer,
                        eligible: false,
                    },
                    recorder,
                );
                continue;
            }
            let arc = is_command(command, "G2") || is_command(command, "G3");
            let arc_admitted = arc && super::motion::arc::admits(code);
            let arc_internal = arc_admitted.then(|| arc_internal_g1_lines(code, command, &state));
            let arc_start = state.position;
            let start_axis_known = state.axis_position_known;
            state.motions_indexed(code, &mut motion_blocks);
            for motion in &motion_blocks {
                used_filaments.motion(motion.block.delta, false, state.wiping, &filaments);
                printable_area.motion(
                    motion.block.delta,
                    motion.end,
                    state.wiping,
                    filaments.selection().1,
                );
            }
            classify_motion_seams(
                (command, arc_start),
                &mut seams,
                &motion_blocks,
                &mut state,
                (&mut seam_vertices, &mut cache_eligible),
            );
            let end_axis_known = state.axis_known_after(arc, start_axis_known);
            let is_retract = is_command(command, "G10") || is_command(command, "G11");
            if is_retract || ((!arc || arc_admitted) && word(code, 'F').is_some()) {
                recorder.set_feedrate(state.feedrate, arc);
            }
            let axis_home = is_command(command, "G0") || is_command(command, "G1");
            let base_id =
                g1_line_id + usize::from(axis_home || is_command(command, "G28") || arc_admitted);
            let mut start = line_start;
            let last_segment = motion_blocks.len().saturating_sub(1);
            let mut rewritten = None;
            for (segment, motion) in motion_blocks.iter().enumerate() {
                let vertex = recorder.next_vertex();
                exclusion.check_recorded(
                    &state,
                    &filaments,
                    ExclusionRecordedMotion {
                        start,
                        end: motion.end,
                        start_axis_known,
                        end_axis_known,
                        source: index + 1,
                        move_id: recorder.move_count(),
                        homing: command == "G28",
                    },
                );
                let motion_rewrite = recorder.motion(RecordedMotion {
                    source: index + 1,
                    start,
                    end: motion.end,
                    wiping: state.wiping,
                    linear: !arc,
                    seam: seam_vertices.get(segment).copied().flatten(),
                });
                rewritten = (segment == last_segment)
                    .then_some(motion_rewrite)
                    .flatten();
                recorder.queue_block(vertex);
                let motion_id = motion.index * usize::from(arc);
                timing.push(
                    &motion.block,
                    Metadata {
                        id: base_id + motion_id,
                        remaining: arc_internal.map_or(0, |internal| internal - motion.index),
                        prepare: prepare_stage,
                        first_layer,
                        eligible: cache_eligible[segment],
                    },
                    recorder,
                );
                start = motion.end;
            }
            if let Some(z) = rewritten {
                state.position[2] = z;
                seams.set_last_vertex_z(z);
            }
            g1_line_id = base_id + arc_internal.unwrap_or(0);
            saw_motion_command |= is_progress_motion(code);
        }
        timing.finish(recorder);
        Self {
            line_count,
            total: timing.total,
            custom_gcode_times: timing.custom_gcode_times,
            stop_times: timing.stop_times,
            prepare: f64::from(timing.prepare),
            initial_layer_time: timing.initial_layer_time,
            highest_bed_temperature,
            print_statistics: crate::PrintEstimatedStatistics {
                total_filament_changes: filaments.changes,
                total_travel_distance: recorder.travel_distance(),
                ..used_filaments.finish(filaments.selection().1)
            },

            printable_area,
            cache: timing.cache,
            exclusion,
        }
    }
}
