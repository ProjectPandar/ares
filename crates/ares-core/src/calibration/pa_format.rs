//! Axis formatting shared by the pressure-advance writer
//! (`GCodeWriter.cpp:1692-1733`).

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
