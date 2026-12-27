use super::estimate::Estimate;
use super::moves::{MoveRecorder, RecordMode};
use super::{ProcessorConfig, complete_result, summarize_estimate};

pub(crate) fn analyze_final_gcode(
    text: &str,
    machine_load_filament_time: f64,
    config: &ProcessorConfig<'_>,
) -> crate::StreamedGCode {
    let mode = if config.record_moves {
        RecordMode::Full
    } else {
        RecordMode::StatsOnly
    };
    let mut recorder = MoveRecorder::new(config, mode);
    let mut estimate = Estimate::record(
        text.lines(),
        machine_load_filament_time,
        config,
        &mut recorder,
        None,
    );
    let result = if config.record_moves {
        recorder.finish(std::convert::identity)
    } else {
        Default::default()
    };
    // The edit can select any resolved filament, not only ones used by the writer.
    let print_statistics = summarize_estimate(&mut estimate, config.settings, |_| true);
    complete_result(result, estimate, config, text.len(), print_statistics)
}
