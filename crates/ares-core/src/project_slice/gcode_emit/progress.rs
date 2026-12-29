//! `GCodeWriter::update_progress` (`GCodeWriter.cpp:775-791`).

use crate::GCodeFlavor;

pub(in crate::project_slice::gcode_emit) fn update_progress(
    output: &mut Vec<u8>,
    flavor: GCodeFlavor,
    disable_m73: bool,
    gcode_comments: bool,
    num: usize,
    total: usize,
    allow_100: bool,
) {
    if !matches!(flavor, GCodeFlavor::MakerWare | GCodeFlavor::Sailfish)
        || disable_m73
        || total == 0
    {
        return;
    }
    let percent = (100.0 * num as f64 / total as f64 + 0.5).floor() as usize;
    let percent = if allow_100 { percent } else { percent.min(99) };
    let comment = if gcode_comments {
        " ; update progress"
    } else {
        ""
    };
    output.extend_from_slice(format!("M73 P{percent}{comment}\n").as_bytes());
}
