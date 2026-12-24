//! `GCodeWriter.cpp::_spiral_travel_to_z:1200-1275` (345efec64c7b).

use super::{EmitState, z_feedrate};
use crate::geometry::arc_welder::arc_discretization_steps;
use crate::project_slice::gcode_emit::motion::format::Precision;

pub(super) fn append(output: &mut Vec<u8>, state: &mut EmitState, raised_z: f64, i: f64, j: f64) {
    // GCodeWriter.cpp:1200–1208; BeltKinematics always requires coupled XYZ.
    if state.belt.is_some() {
        super::append_linear(output, state, raised_z, " ; spiral lift Z");
        state.record_z(raised_z);
        return;
    }
    let feedrate = z_feedrate(state);
    let precision = state.configured_precision();
    let comment = if state.options.gcode_comments {
        " ; spiral lift Z"
    } else {
        ""
    };
    if state.options.enable_arc_fitting {
        if state.options.gcode_comments {
            output.extend_from_slice(b"G17 ; XY plane for arc\n");
        } else {
            output.extend_from_slice(b"G17\n");
        }
        output.extend_from_slice(
            format!(
                "G3 Z{} I{} J{} P1  F{}{comment}\n",
                precision.axis(raised_z),
                precision.axis(i),
                precision.axis(j),
                state.feedrate.format(feedrate)
            )
            .as_bytes(),
        );
    } else {
        let z_start = state.writer_z.unwrap_or(state.layer_z);
        // `GCodeWriter.cpp:1221-1222`: the plate offset comes off the writer position first.
        let x = state.x - state.xy_offset.0;
        let y = state.y - state.xy_offset.1;
        let center_x = x + i;
        let center_y = y + j;
        let radius = (i * i + j * j).sqrt();
        let resolution = state.options.arc_fitting_tolerance;
        let segments = if resolution > 0.0 {
            arc_discretization_steps(radius, std::f64::consts::TAU, resolution).clamp(8, 128)
        } else {
            128
        };
        let start_angle = (y - center_y).atan2(x - center_x);
        output.reserve(segments * 40);
        output.extend_from_slice(
            format!("G1 F{}{comment}\n", state.feedrate.format(feedrate)).as_bytes(),
        );
        for index in 1..segments {
            let progress = index as f64 / segments as f64;
            let angle = start_angle + std::f64::consts::TAU * progress;
            append_point(
                output,
                center_x + radius * angle.cos(),
                center_y + radius * angle.sin(),
                z_start + (raised_z - z_start) * progress,
                &precision,
            );
        }
        append_point(output, x, y, raised_z, &precision);
    }
    state.current_feedrate = feedrate;
    state.record_z(raised_z);
}

fn append_point(output: &mut Vec<u8>, x: f64, y: f64, z: f64, precision: &Precision) {
    output.extend_from_slice(
        format!(
            "G1 X{} Y{} Z{}\n",
            precision.axis(x),
            precision.axis(y),
            precision.axis(z)
        )
        .as_bytes(),
    );
}
