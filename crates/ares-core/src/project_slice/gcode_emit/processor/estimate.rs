//! `GCodeProcessor` motion accounting and exported progress-time lookup.

mod commands;
mod custom_time;
pub(super) mod elapsed;
pub(super) mod export_cache;
mod fast_arc;
mod fast_comment;
mod fast_linear;
mod motion;
pub(super) mod options_z;
mod seam;
mod session;
pub(in crate::project_slice::gcode_emit) mod stream;
mod timing;

use super::super::hybrid::ExportDiagnostics;
use super::ProcessorConfig;
use super::exclusion_volume_check::ExclusionVolumePathChecker;
use super::motion::MotionState;
use super::motion_util::{command_word, is_command, word};
use super::moves::MoveRecorder;
use super::stop_times::StopTimes;
use crate::gcode_processor::printable_area::PrintableAreaTracker;
use seam::SeamDetector;
use timing::{Metadata, Timing};

pub(in crate::project_slice::gcode_emit) struct Estimate {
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
        config: &'a ProcessorConfig<'a>,
        recorder: &mut MoveRecorder<'a>,
        mut diagnostics: Option<ExportDiagnostics<'_>>,
    ) -> Self {
        let mut session = session::EstimateSession::new(machine_load_filament_time, config);
        for line in lines {
            session.push_line(line, recorder, diagnostics.as_mut());
        }
        session.finish(recorder)
    }
}
