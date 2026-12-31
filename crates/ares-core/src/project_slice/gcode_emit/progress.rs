//! `GCodeWriter::update_progress` (`GCodeWriter.cpp:775-791`).

use super::motion::EmitState;
use crate::GCodeFlavor;

fn eligible(state: &EmitState, disable_m73: bool) -> bool {
    matches!(
        state.options.gcode_flavor,
        GCodeFlavor::MakerWare | GCodeFlavor::Sailfish
    ) && !disable_m73
}

fn write(output: &mut Vec<u8>, state: &EmitState, percent: usize) {
    let comment = if state.options.gcode_comments {
        " ; update progress"
    } else {
        ""
    };
    output.extend_from_slice(format!("M73 P{percent}{comment}\n").as_bytes());
}

pub(in crate::project_slice::gcode_emit) fn layer(
    output: &mut Vec<u8>,
    state: &EmitState,
    disable_m73: bool,
    num: usize,
    total: usize,
) {
    if !eligible(state, disable_m73) || total == 0 {
        return;
    }
    let percent = (100.0 * num as f64 / total as f64 + 0.5).floor() as usize;
    write(output, state, percent.min(99));
}

pub(in crate::project_slice::gcode_emit) fn finish(
    output: &mut Vec<u8>,
    state: &EmitState,
    disable_m73: bool,
) {
    if eligible(state, disable_m73) && state.total_layer_count > 0 {
        write(output, state, 100);
    }
}
