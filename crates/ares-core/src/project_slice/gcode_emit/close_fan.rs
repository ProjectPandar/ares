//! `close_fan_the_first_x_layers` value selection.
//!
//! `Config.hpp:670-690` reads an empty `ConfigOptionInts` through the
//! out-of-range `values.front()` branch (undefined behavior in release
//! builds). Measured Native output for an empty operand equals the registered
//! default `1` on both tested printers and independent of the saved value;
//! port that result without the out-of-range read.

/// Registered default of `close_fan_the_first_x_layers` (`ConfigOptionInts`,
/// default `[1]`).
const DEFAULT_CLOSE_FAN_LAYERS: i32 = 1;

/// Selects the layer count for `index`, falling back to the first configured
/// value and then to the registered default when the vector is empty.
pub(in crate::project_slice::gcode_emit) fn close_fan_layers(
    values: &[crate::OrcaInt],
    index: usize,
) -> i32 {
    values
        .get(index)
        .or_else(|| values.first())
        .map_or(DEFAULT_CLOSE_FAN_LAYERS, |value| value.0)
}
