//! `GCode::calc_max_volumetric_speed` (`GCode.cpp:9180-9199`). Failed tokens
//! are skipped; G-code emission has no stderr diagnostic sink.

pub(super) fn calc_max_volumetric_speed(
    layer_height: f64,
    line_width: f64,
    coefficients: &str,
) -> f64 {
    let mut values = [0.0_f64; 6];
    let mut parsed = 0_usize;
    let mut remaining = coefficients;
    while !remaining.is_empty() {
        let (token, rest) = remaining.split_once(' ').unwrap_or((remaining, ""));
        remaining = rest;
        let Some(value) =
            crate::scalar_float_prefix(token).and_then(|prefix| prefix.parse::<f64>().ok())
        else {
            continue;
        };
        if parsed < values.len() {
            values[parsed] = value;
        }
        parsed += 1;
    }
    if parsed != values.len() || values.iter().all(|value| *value == 0.0) {
        return f64::MAX;
    }

    let x = layer_height;
    let y = line_width;
    values[0] * x * x
        + values[1] * y * y
        + values[2] * x * y
        + values[3] * x
        + values[4] * y
        + values[5]
}
