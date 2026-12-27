use super::ProcessorConfig;
use super::estimate::Estimate;
use super::moves::{MoveRecorder, RecordMode};
use crate::ProjectSettings;
use crate::gcode_processor::printable_area::{PrintableAreaCheck, check_moves_exact};

pub(super) fn exact_check(
    text: &str,
    machine_load_filament_time: f64,
    config: &ProcessorConfig<'_>,
    settings: &ProjectSettings,
    xy_offset: [f64; 2],
) -> Result<PrintableAreaCheck, crate::SliceError> {
    let mut recorder = MoveRecorder::new(config, RecordMode::Full);
    recorder.set_position_origin(xy_offset);
    let _ = Estimate::record(
        text.lines(),
        machine_load_filament_time,
        config,
        &mut recorder,
        None,
    );
    check_moves_exact(
        recorder.moves(),
        recorder.tag_changes(),
        settings,
        xy_offset,
    )
}
