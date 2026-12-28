//! FanMover construction gate (`GCode.cpp:3727-3740`).

use crate::GCodeFlavor;
use crate::project_slice::gcode_emit::fan_mover::FanMover;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(in crate::project_slice::gcode_emit) fn gate(
    traversal: &PreparedPostClassicTraversal,
) -> Option<FanMover> {
    let gcode = &traversal.resolved.views.full.printer.gcode;
    let speedup_time = gcode.fan_speedup_time.0;
    let kickstart = gcode.fan_kickstart.0;
    (speedup_time != 0.0 || kickstart > 0.0).then(|| {
        let relative_e = gcode.use_relative_e_distances.0;
        let flavor: GCodeFlavor = gcode.gcode_flavor;
        let high_precision = traversal
            .resolved
            .views
            .full
            .process
            .gcode
            .high_precision_gcode
            .0;
        FanMover::new(
            f64::from((speedup_time as f32).abs()),
            kickstart,
            gcode.fan_speedup_overhangs.0,
            relative_e,
            (
                flavor,
                traversal.resolved.views.full.process.print.gcode_comments.0,
                high_precision,
                gcode.part_cooling_fan_min_pwm.0,
            ),
        )
    })
}
