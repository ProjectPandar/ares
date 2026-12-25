use super::super::{options::helpers::rounded_acceleration, set_accel_and_jerk};
use super::EmitState;

/// Measured narrowing of the resolved first-layer travel acceleration:
/// truncate toward zero, then reduce modulo 2^32 (`GCode.cpp:10523-10527`).
fn first_layer_travel_acceleration(value: f64) -> u32 {
    value.trunc().rem_euclid(4_294_967_296.0) as u32
}

/// `travel_length` is the straight travel in scaled units: `GCode.cpp:10533`
/// reads it before the avoid-crossing detour replaces the line (`:10576`).
pub(in crate::project_slice::gcode_emit) fn begin_path_travel(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    destination_feature: &str,
    travel_length: f64,
) {
    let is_short_travel = travel_length < state.options.short_travel_distance / state.scale_factor;
    let acceleration = if state.options.default_acceleration.is_nan()
        || state.options.default_acceleration <= 0.0
    {
        None
    } else if state.on_first_layer {
        let initial_layer_travel_acceleration =
            first_layer_travel_acceleration(state.options.initial_layer_travel_acceleration);
        (initial_layer_travel_acceleration > 0)
            .then_some(f64::from(initial_layer_travel_acceleration))
    } else {
        // `GCode.cpp:10535-10548`: a wall value of 0 is not replaced by the
        // travel value.
        let value = match destination_feature {
            "Overhang wall" if is_short_travel => state.options.bridge_acceleration,
            "Outer wall" if is_short_travel => state.options.outer_wall_acceleration,
            _ => state.options.travel_acceleration,
        };
        (value > 0.0).then_some(value)
    };
    let jerk = if state.on_first_layer {
        if state.options.default_jerk > 0.0 && state.options.initial_layer_travel_jerk > 0.0 {
            state.options.initial_layer_travel_jerk
        } else {
            0.0
        }
    } else if state.options.default_jerk.is_nan() || state.options.default_jerk <= 0.0 {
        0.0
    } else if is_short_travel && matches!(destination_feature, "Outer wall" | "Overhang wall") {
        if state.options.outer_wall_jerk > 0.0 {
            state.options.outer_wall_jerk
        } else {
            0.0
        }
    } else {
        state.options.travel_jerk
    };
    set_accel_and_jerk(
        output,
        state,
        acceleration.map(rounded_acceleration).unwrap_or(0),
        jerk,
        true,
    );
}
