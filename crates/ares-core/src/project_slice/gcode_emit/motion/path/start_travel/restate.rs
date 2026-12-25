//! The post-travel z re-statement (`GCode.cpp:6381-6386`) plus the
//! retracted-path descent of an eager-lifted nozzle.

use crate::project_slice::gcode_emit::motion::{EmitState, travel};

/// `GCodeWriter::travel_to_z` with `force` (`GCodeWriter.cpp:1156-1173`):
/// always writes the Z line and cancels the lift.
fn force_z(output: &mut Vec<u8>, state: &mut EmitState, z: f64, comment: &str) {
    let z_feedrate = travel::lift_z_feedrate_at(state, z);
    output.extend_from_slice(
        format!(
            "G1 {} F{}{comment}\n",
            state.z_words(z),
            state.feedrate.format(z_feedrate)
        )
        .as_bytes(),
    );
    state.current_feedrate = z_feedrate;
    state.record_z(z);
    state.lifted = false;
    state.lifted_amount = 0.0;
    state.template_lifted = false;
}

pub(super) struct RestateContext {
    pub(super) is_sloped: bool,
    pub(super) contour_z: Option<f64>,
    pub(super) undefined_at_entry: bool,
    pub(super) slope_needs_z_travel: bool,
}

pub(super) fn restate(output: &mut Vec<u8>, state: &mut EmitState, context: RestateContext) {
    let RestateContext {
        is_sloped,
        contour_z,
        undefined_at_entry,
        slope_needs_z_travel,
    } = context;
    // `GCode.cpp:9378-9383`: the forced nominal Z after the first-point
    // travel. `m_need_change_layer_lift_z` is only left when `travel_to` had
    // a one-point route: every leg branch resets it (`GCode.cpp:10650-10679`).
    if !slope_needs_z_travel && (undefined_at_entry || state.layer_change_travel_pending) {
        let comment = if undefined_at_entry {
            travel::gcode_comment(state, " ; ensure Z matches planned layer height")
        } else {
            ""
        };
        force_z(output, state, state.layer_z, comment);
    }
    let precision = state.configured_precision();
    let differs = |state: &EmitState, z: f64| {
        precision.quantize_xyz(z) != precision.quantize_xyz(state.writer_z.unwrap_or(state.layer_z))
    };
    if let Some(z) = contour_z {
        // `GCode.cpp:9387-9395`
        if differs(state, z) {
            let comment = travel::gcode_comment(state, " ; set Z for contouring");
            force_z(output, state, z, comment);
        }
    } else if !is_sloped && differs(state, state.layer_z) {
        // `GCode.cpp:9396-9401`: sloped paths never enter this reset,
        // including slope ends with constant Z ratios.
        let comment = travel::gcode_comment(state, " ; reset Z after contouring");
        force_z(output, state, state.layer_z, comment);
    }
    // `GCode.cpp:9408`, `GCode.hpp:311`: `unretract` is the writer's
    // `unlift` followed by the E restoration, whatever the travel did.
    travel::unlift(output, state);
    if is_sloped || contour_z.is_some() {
        state.scarf_z = state.writer_z;
    }
    travel::unretract(output, state);
}
