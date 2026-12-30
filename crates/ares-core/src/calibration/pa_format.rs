//! Number and command formatting shared by the pressure-advance writer
//! (`GCodeWriter.cpp:599-645,1692-1733`).

use crate::GCodeFlavor;
pub(crate) fn clamp_limit(value: f64, limit: f64) -> f64 {
    if limit > 0.0 && value > limit {
        limit
    } else {
        value
    }
}

pub(crate) fn is_approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

pub(crate) fn quantize(value: f64, digits: usize) -> f64 {
    let scale = 10_f64.powi(digits as i32);
    (value * scale).round() / scale
}

/// `GCodeFormatter::emit_axis` (`GCodeWriter.cpp:1692-1733`): strips trailing
/// fractional zeros and the leading zero before the decimal point.
pub(crate) fn axis_word(axis: char, value: f64, digits: usize) -> String {
    let scale = 10_f64.powi(digits as i32);
    let scaled = (value * scale).round() as i64;
    let negative = scaled < 0;
    let abs = scaled.unsigned_abs();
    let unit = 10_u64.pow(digits as u32);
    let int_part = abs / unit;
    let frac_part = abs % unit;
    let mut text = String::new();
    text.push(' ');
    text.push(axis);
    if negative {
        text.push('-');
    }
    if int_part > 0 {
        text.push_str(&int_part.to_string());
    }
    if frac_part > 0 {
        text.push('.');
        let frac = format!("{frac_part:0digits$}");
        text.push_str(frac.trim_end_matches('0'));
    }
    if int_part == 0 && frac_part == 0 {
        text.push('0');
    }
    text
}

pub(crate) fn float_string(value: f64) -> String {
    if value == value.round() {
        format!("{value:.0}")
    } else {
        let text = format!("{value}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

pub(crate) fn format_precision2(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub(crate) fn format_pa(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    if !value.is_finite() {
        return value.to_string().to_ascii_lowercase();
    }
    let scientific = format!("{value:.3e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation");
    let exponent: i32 = exponent.parse().expect("formatted exponent");
    if !(-4..4).contains(&exponent) {
        return format!(
            "{}e{exponent:+03}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        );
    }
    let decimals = (3 - exponent) as usize;
    let formatted = format!("{value:.decimals$}");
    if decimals == 0 {
        formatted
    } else {
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

pub(crate) fn jerk_command(
    flavor: GCodeFlavor,
    jerk: f64,
    max_jerk_x: f64,
    max_jerk_y: f64,
) -> String {
    match flavor {
        GCodeFlavor::Klipper => {
            let jerk = clamp_limit(clamp_limit(jerk, max_jerk_x), max_jerk_y);
            format!("SET_VELOCITY_LIMIT SQUARE_CORNER_VELOCITY={jerk}")
        }
        GCodeFlavor::Repetier => {
            let jerk = clamp_limit(clamp_limit(jerk, max_jerk_x), max_jerk_y);
            format!("M207 X{jerk}")
        }
        _ => {
            let jerk_x = clamp_limit(jerk, max_jerk_x);
            let jerk_y = clamp_limit(jerk, max_jerk_y);
            format!("M205 X{jerk_x} Y{jerk_y}")
        }
    }
}
