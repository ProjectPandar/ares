//! Incremental line-by-line state machine for [`Estimate`].

use super::commands::synchronizes_planner;
use super::seam::SeamDetector;
use super::timing::{Metadata, Timing};
use super::{Estimate, fast_arc, fast_comment, fast_linear};
use crate::gcode_processor::printable_area::PrintableAreaTracker;
use crate::project_slice::gcode_emit::hybrid::ExportDiagnostics;
use crate::project_slice::gcode_emit::processor::delays::command_delay;
use crate::project_slice::gcode_emit::processor::elegoo;
use crate::project_slice::gcode_emit::processor::exclusion_volume_check::ExclusionVolumePathChecker;
use crate::project_slice::gcode_emit::processor::filament_change::FilamentChange;
use crate::project_slice::gcode_emit::processor::motion::{IndexedMotion, MotionState};
use crate::project_slice::gcode_emit::processor::motion_util::{
    command_word, is_command, strtod_word,
};
use crate::project_slice::gcode_emit::processor::moves::MoveRecorder;
use crate::project_slice::gcode_emit::processor::moves::tags::ParsedLine;
use crate::project_slice::gcode_emit::processor::schedule::{DelayTarget, PendingDelay};
use crate::project_slice::gcode_emit::processor::slot_limits::{
    NozzleSlotTracker, SlotMachineLimits,
};
use crate::project_slice::gcode_emit::processor::used_filaments::UsedFilaments;
use crate::project_slice::gcode_emit::processor::{ProcessorConfig, ProcessorLimits};

pub(in crate::project_slice::gcode_emit::processor) struct EstimateSession<'a> {
    limits: ProcessorLimits,
    pub(super) timing: Timing,
    pub(super) state: MotionState,
    pub(super) prepare_stage: bool,
    skip_end_gcode_delays: bool,
    measure_g29_time: bool,
    g29_time_added: bool,
    pub(super) filaments: FilamentChange<'a>,
    nozzle_slots: NozzleSlotTracker<'a>,
    pub(super) exclusion: ExclusionVolumePathChecker,
    pub(super) used_filaments: UsedFilaments<'a>,
    pub(super) printable_area: Option<PrintableAreaTracker>,
    elegoo: Option<elegoo::Model>,
    filament_count: usize,
    pub(super) g1_line_id: usize,
    pub(super) seams: SeamDetector,
    pub(super) motion_blocks: Vec<IndexedMotion>,
    pub(super) seam_vertices: Vec<Option<[f32; 3]>>,
    pub(super) cache_eligible: Vec<bool>,
    highest_bed_temperature: i32,
    line_count: usize,
    allow_pa_fast_bounds: bool,
    manual_filament_change: bool,
    pa_bounds: [f64; 4],
}

impl<'a> EstimateSession<'a> {
    pub(in crate::project_slice::gcode_emit::processor) fn new(
        machine_load_filament_time: f64,
        config: &'a ProcessorConfig<'a>,
    ) -> Self {
        let limits = config.limits;
        Self {
            limits,
            timing: Timing::new(limits.gcode_flavor),
            state: MotionState::with_slot_limits(
                limits,
                SlotMachineLimits::from_config(config.settings, limits.gcode_flavor),
                config.retraction.clone(),
            ),
            prepare_stage: false,
            skip_end_gcode_delays: false,
            measure_g29_time: false,
            g29_time_added: false,
            filaments: FilamentChange::new(config, machine_load_filament_time),
            nozzle_slots: NozzleSlotTracker::new(config),
            exclusion: ExclusionVolumePathChecker::configure(config.settings),
            used_filaments: UsedFilaments::new(config),
            printable_area: config
                .check_printable_area
                .then(|| PrintableAreaTracker::new(config.settings, config.xy_offset)),
            elegoo: elegoo::Model::from_printer_model(
                &config.settings.printer.remaining.printer_model.0,
            ),
            filament_count: config.settings.filament.gcode.filament_diameter.0.len(),
            g1_line_id: 0,
            seams: SeamDetector::new(config.detect_layer_based_on_tag),
            motion_blocks: Vec::new(),
            seam_vertices: Vec::new(),
            cache_eligible: Vec::new(),
            highest_bed_temperature: 0,
            line_count: 0,
            allow_pa_fast_bounds: !config.settings.printer.remaining.belt_printer.0,
            manual_filament_change: config.settings.printer.gcode.manual_filament_change.0,
            pa_bounds: [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
        }
    }

    pub(in crate::project_slice::gcode_emit::processor) fn push_line(
        &mut self,
        line: &str,
        recorder: &mut MoveRecorder<'a>,
        mut diagnostics: Option<&mut ExportDiagnostics<'_>>,
    ) {
        let index = self.line_count;
        self.line_count = index + 1;
        if let Some(diag) = diagnostics.as_deref_mut() {
            diag.line(line);
        }
        let mut fast_ctx = fast_linear::FastLinearContext {
            state: &mut self.state,
            recorder,
            timing: &mut self.timing,
            seams: &mut self.seams,
            used_filaments: &mut self.used_filaments,
            printable_area: &mut self.printable_area,
            filaments: &mut self.filaments,
            exclusion: &mut self.exclusion,
            g1_line_id: &mut self.g1_line_id,
            prepare_stage: self.prepare_stage,
            allow_pa_fast_bounds: self.allow_pa_fast_bounds,
            pa_bounds: &mut self.pa_bounds,
        };
        if fast_linear::try_record(index, line, &mut fast_ctx)
            || fast_arc::try_record(index, line, &mut fast_ctx)
        {
            return;
        }
        if fast_comment::try_record(
            index,
            line,
            &mut fast_comment::FastNonMotionContext {
                state: &mut self.state,
                recorder,
                timing: &mut self.timing,
                seams: &mut self.seams,
                used_filaments: &mut self.used_filaments,
                printable_area: &mut self.printable_area,
                filaments: &mut self.filaments,
                g1_line_id: self.g1_line_id,
                bbl_printer: self.limits.bbl_printer,
                manual_filament_change: self.manual_filament_change,
                prepare_stage: &mut self.prepare_stage,
                skip_end_gcode_delays: &mut self.skip_end_gcode_delays,
                pa_bounds: &mut self.pa_bounds,
            },
        ) {
            return;
        }
        self.push_general_line(index, line, recorder, diagnostics.as_deref());
    }

    fn push_general_line(
        &mut self,
        index: usize,
        line: &str,
        recorder: &mut MoveRecorder<'a>,
        diagnostics: Option<&ExportDiagnostics<'_>>,
    ) {
        self.pa_bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        self.seams.role(line, self.limits.bbl_printer);
        self.used_filaments.tags(line, self.filaments.selection().1);
        if let Some(tracker) = &mut self.printable_area {
            tracker.tag(line, self.limits.bbl_printer);
        }
        let parsed = ParsedLine::new(line, self.limits.bbl_printer);
        if let Some(wiping) = parsed.wiping {
            self.state.set_wiping(wiping);
        }
        if let Some(role) = super::fast_comment::role_tag(line, self.limits.bbl_printer) {
            self.prepare_stage = role == "Custom" && self.g1_line_id == 0;
        }
        if line.trim() == "; MACHINE_END_GCODE_START" {
            self.skip_end_gcode_delays = true;
        }
        let code = crate::project_slice::gcode_emit::processor::virtual_motion::command(line)
            .unwrap_or_else(|| line.split(';').next().unwrap_or_default().trim());
        let command = command_word(code);
        // GCodeProcessor.cpp:2871-2921,6728-6742: record M140/M190's greatest S value.
        if (is_command(command, "M140") || is_command(command, "M190"))
            && let Some(temperature) = strtod_word(code, 'S')
        {
            self.highest_bed_temperature = self.highest_bed_temperature.max(temperature as i32);
        }
        let line_start = [
            self.state.position[0],
            self.state.position[1],
            self.state.position[2],
            self.state.e_position,
        ];
        recorder.machine(&self.state);
        recorder.line(index + 1, parsed, self.g1_line_id, line_start);
        let first_layer = recorder.is_first_layer();
        if let Some(kind) = parsed
            .custom
            .and_then(|tag| tag.time_kind(self.filaments.current_filament()))
        {
            self.timing
                .custom(self.g1_line_id, kind, self.state.klipper, recorder);
        }
        if matches!(
            parsed.custom,
            Some(super::super::moves::tags::CustomTag::ColorChange { filament, .. })
                if filament == self.filaments.selection().1
        ) {
            self.used_filaments.flush_color_change_cache();
        }
        if is_command(command, "M622") && strtod_word(code, 'J').unwrap_or(0.0).round() == 1.0 {
            self.measure_g29_time = true;
        } else if is_command(command, "M623") {
            self.measure_g29_time = false;
        }
        let is_g29 = is_command(command, "G29");
        let g29_adds_time =
            is_g29 && (!self.limits.bbl_printer || self.measure_g29_time) && !self.g29_time_added;
        self.g29_time_added |= g29_adds_time;
        let delay = match is_g29 {
            true if !g29_adds_time => None,
            _ => command_delay(code),
        };
        if synchronizes_planner(
            code,
            g29_adds_time,
            self.limits.gcode_flavor,
            self.skip_end_gcode_delays,
        ) {
            self.timing.flush(
                self.state.klipper,
                delay.map(|seconds| PendingDelay {
                    target: DelayTarget::Any,
                    seconds: seconds as f32,
                }),
                recorder,
            );
        }
        let previous_selection = self.filaments.selection();
        let initialized = self.filaments.initialized();
        let purge = self.elegoo.and_then(|model| {
            model.purge(code, self.filament_count, [line_start[0], line_start[1]])
        });
        let parsed_change = if let Some(purge) = &purge {
            recorder.elegoo_purge_temperature(
                self.filaments.physical_for(purge.filament),
                purge.temperature,
            );
            Some(super::super::filament_change::ParsedToolChange {
                filament: purge.filament,
                nozzle_id: None,
                change: self
                    .filaments
                    .elegoo_purge(purge.filament, purge.seconds, diagnostics),
            })
        } else {
            self.filaments.command_with_nozzle(code, line, diagnostics)
        };
        if let Some(parsed) = parsed_change {
            self.nozzle_slots
                .record_tool(parsed.filament, parsed.nozzle_id);
        }
        let change = parsed_change.and_then(|parsed| parsed.change);
        let extruder_id = self.filaments.extruder_id();
        self.state.active_extruder = usize::try_from(extruder_id).unwrap_or(0);
        if change.is_some() || parsed_change.is_some_and(|parsed| parsed.nozzle_id.is_some()) {
            let slot = self.nozzle_slots.machine_config_idx(extruder_id);
            self.state.set_machine_config_idx(slot);
        }
        if change.is_some() && initialized {
            self.used_filaments
                .tool_change(previous_selection.0, previous_selection.1);
        } else if change.is_some() {
            self.used_filaments.initial_tool_change();
        }
        if let Some(purge) = &purge {
            self.used_filaments.elegoo_purge(
                self.filaments.physical_for(purge.filament),
                initialized.then_some(previous_selection.1),
                purge,
            );
        }
        if let Some((filament, extra_time)) = change {
            let vertex = recorder.next_vertex();
            recorder.tool_change(index + 1, filament, line_start);
            recorder.queue_block(vertex);
            self.timing.push(
                &super::commands::tool_change_block(self.state.klipper),
                Metadata {
                    id: self.g1_line_id,
                    remaining: 0,
                    prepare: self.prepare_stage,
                    first_layer,
                    eligible: false,
                },
                recorder,
            );
            self.timing.flush(
                self.state.klipper,
                Some(PendingDelay {
                    target: DelayTarget::ToolChange,
                    seconds: extra_time,
                }),
                recorder,
            );
        }
        self.push_motion_line((index, first_layer), code, line_start, recorder);
    }

    pub(in crate::project_slice::gcode_emit::processor) fn finish(
        mut self,
        recorder: &mut MoveRecorder<'a>,
    ) -> Estimate {
        self.timing.finish(recorder);
        Estimate {
            line_count: self.line_count,
            total: self.timing.total,
            custom_gcode_times: self.timing.custom_gcode_times,
            stop_times: self.timing.stop_times,
            prepare: f64::from(self.timing.prepare),
            initial_layer_time: self.timing.initial_layer_time,
            highest_bed_temperature: self.highest_bed_temperature,
            print_statistics: crate::PrintEstimatedStatistics {
                total_filament_changes: self.filaments.changes,
                total_extruder_changes: self.filaments.extruder_changes,
                total_filament_load_time: self.filaments.total_load_time,
                total_filament_unload_time: self.filaments.total_unload_time,
                total_tool_change_time: self.filaments.total_tool_change_time,
                total_travel_distance: recorder.travel_distance(),
                total_travel_moves: recorder.travel_moves(),
                ..self.used_filaments.finish(self.filaments.selection().1)
            },
            printable_area: self.printable_area,
            cache: self.timing.cache,
            exclusion: self.exclusion,
        }
    }
}
