//! Digit and number glyph drawing (`calib.cpp:100-309`).

use super::pa_draw::{DigitMode, PaDraw, PaMove};
use super::pa_gcode::PaWriter;

/// `CalibPressureAdvance::draw_digit` (`calib.cpp:100-278`).
#[derive(Clone, Copy)]
pub(crate) struct PaGlyph {
    pub line_width: f64,
    pub e_per_mm: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct PaNumber {
    pub glyph: PaGlyph,
    pub speed: f64,
}

pub(crate) fn draw_digit(
    draw: &mut PaDraw,
    writer: &mut PaWriter,
    start: [f64; 2],
    c: char,
    glyph: PaGlyph,
) -> String {
    let (startx, starty) = (start[0], start[1]);
    let line_width = glyph.line_width;
    let e_per_mm = glyph.e_per_mm;
    let len = draw.digit_segment_len;
    let gap = line_width / 2.0;
    let de = e_per_mm * len;
    let two_de = de * 2.0;
    let [
        p0,
        p0_5,
        p1,
        p2,
        p3,
        p4,
        p4_5,
        p5,
        gap_p0_toward_p3,
        gap_p2_toward_p3,
        dot_direction,
    ];
    match draw.mode {
        DigitMode::BottomToTop => {
            p0 = [startx, starty];
            p0_5 = [startx, starty + len / 2.0];
            p1 = [startx, starty + len];
            p2 = [startx + len, starty + len];
            p3 = [startx + len, starty];
            p4 = [startx + len * 2.0, starty];
            p4_5 = [startx + len * 2.0, starty + len / 2.0];
            p5 = [startx + len * 2.0, starty + len];
            gap_p0_toward_p3 = [p0[0] + gap, p0[1]];
            gap_p2_toward_p3 = [p2[0], p2[1] + gap];
            dot_direction = [-len / 2.0, 0.0];
        }
        DigitMode::LeftToRight => {
            p0 = [startx, starty];
            p0_5 = [startx + len / 2.0, starty];
            p1 = [startx + len, starty];
            p2 = [startx + len, starty - len];
            p3 = [startx, starty - len];
            p4 = [startx, starty - len * 2.0];
            p4_5 = [startx + len / 2.0, starty - len * 2.0];
            p5 = [startx + len, starty - len * 2.0];
            gap_p0_toward_p3 = [p0[0], p0[1] - gap];
            gap_p2_toward_p3 = [p2[0] - gap, p2[1]];
            dot_direction = [0.0, len / 2.0];
        }
    }
    let mut gcode = String::new();
    let line =
        |draw: &mut PaDraw, writer: &mut PaWriter, pt: [f64; 2], de: f64, gcode: &mut String| {
            *gcode += &writer.extrude_to_xy(pt, de, "");
            draw.last_pos = pt;
        };
    match c {
        '0' => {
            gcode += &draw.move_to(writer, PaMove::xy(p0, "Glyph: 0"));
            line(draw, writer, p1, de, &mut gcode);
            line(draw, writer, p5, two_de, &mut gcode);
            line(draw, writer, p4, de, &mut gcode);
            line(draw, writer, gap_p0_toward_p3, two_de, &mut gcode);
        }
        '1' => {
            gcode += &draw.move_to(writer, PaMove::xy(p0_5, "Glyph: 1"));
            line(draw, writer, p4_5, two_de, &mut gcode);
        }
        '2' => {
            gcode += &draw.move_to(writer, PaMove::xy(p0, "Glyph: 2"));
            for pt in [p1, p2, p3, p4, p5] {
                line(draw, writer, pt, de, &mut gcode);
            }
        }
        '3' => {
            gcode += &draw.move_to(writer, PaMove::xy(p0, "Glyph: 3"));
            line(draw, writer, p1, de, &mut gcode);
            line(draw, writer, p5, two_de, &mut gcode);
            line(draw, writer, p4, de, &mut gcode);
            gcode += &draw.move_to(writer, PaMove::xy(gap_p2_toward_p3, ""));
            line(draw, writer, p3, de, &mut gcode);
        }
        '4' => {
            gcode += &draw.move_to(writer, PaMove::xy(p0, "Glyph: 4"));
            line(draw, writer, p3, de, &mut gcode);
            line(draw, writer, p2, de, &mut gcode);
            gcode += &draw.move_to(writer, PaMove::xy(p1, ""));
            line(draw, writer, p5, two_de, &mut gcode);
        }
        '5' => {
            gcode += &draw.move_to(writer, PaMove::xy(p1, "Glyph: 5"));
            for pt in [p0, p3, p2, p5, p4] {
                line(draw, writer, pt, de, &mut gcode);
            }
        }
        '6' => {
            gcode += &draw.move_to(writer, PaMove::xy(p1, "Glyph: 6"));
            line(draw, writer, p0, de, &mut gcode);
            line(draw, writer, p4, two_de, &mut gcode);
            line(draw, writer, p5, de, &mut gcode);
            line(draw, writer, p2, de, &mut gcode);
            line(draw, writer, p3, de, &mut gcode);
        }
        '7' => {
            gcode += &draw.move_to(writer, PaMove::xy(p0, "Glyph: 7"));
            line(draw, writer, p1, de, &mut gcode);
            line(draw, writer, p5, two_de, &mut gcode);
        }
        '8' => {
            gcode += &draw.move_to(writer, PaMove::xy(p2, "Glyph: 8"));
            line(draw, writer, p3, de, &mut gcode);
            line(draw, writer, p4, de, &mut gcode);
            line(draw, writer, p5, de, &mut gcode);
            line(draw, writer, p1, two_de, &mut gcode);
            line(draw, writer, p0, de, &mut gcode);
            line(draw, writer, p3, de, &mut gcode);
        }
        '9' => {
            gcode += &draw.move_to(writer, PaMove::xy(p5, "Glyph: 9"));
            line(draw, writer, p1, two_de, &mut gcode);
            line(draw, writer, p0, de, &mut gcode);
            line(draw, writer, p3, de, &mut gcode);
            line(draw, writer, p2, de, &mut gcode);
        }
        '.' => {
            gcode += &draw.move_to(writer, PaMove::xy(p4_5, "Glyph: ."));
            line(
                draw,
                writer,
                [p4_5[0] + dot_direction[0], p4_5[1] + dot_direction[1]],
                de,
                &mut gcode,
            );
        }
        _ => {}
    }
    gcode
}

/// `CalibPressureAdvance::draw_number` (`calib.cpp:280-309`).
pub(crate) fn draw_number(
    draw: &mut PaDraw,
    writer: &mut PaWriter,
    start: [f64; 2],
    value: f64,
    number: PaNumber,
) -> String {
    let (startx, starty) = (start[0], start[1]);
    let text = convert_number_to_string(value, draw.number_len);
    let mut gcode = writer.set_speed(number.speed);
    for (i, c) in text.chars().enumerate() {
        if i >= draw.number_len {
            break;
        }
        let start = match draw.mode {
            DigitMode::BottomToTop => [startx, starty + i as f64 * draw.number_spacing()],
            DigitMode::LeftToRight => [startx + i as f64 * draw.number_spacing(), starty],
        };
        gcode += &draw_digit(draw, writer, start, c, number.glyph);
    }
    gcode
}

pub(crate) fn convert_number_to_string(num: f64, precision: usize) -> String {
    if precision == 0 {
        return format_default_float(num, 6);
    }
    let significant = if num >= 1000.0 {
        precision
    } else {
        precision.saturating_sub(1)
    };
    format_default_float(num, significant.max(1))
}

/// C++ `std::ostream` defaultfloat with `precision` significant digits.
fn format_default_float(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let sci = format!("{value:.*e}", precision.saturating_sub(1));
    let (mantissa, exponent) = sci.split_once('e').expect("scientific notation");
    let exponent: i32 = exponent.parse().expect("formatted exponent");
    if (-4..precision as i32).contains(&exponent) {
        let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
        let fixed = format!("{value:.decimals$}");
        if fixed.contains('.') {
            let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
            if trimmed.is_empty() || trimmed == "-" {
                "0".to_owned()
            } else {
                trimmed.to_owned()
            }
        } else {
            fixed
        }
    } else {
        let trimmed = mantissa.trim_end_matches('0').trim_end_matches('.');
        let sign = if exponent < 0 { '-' } else { '+' };
        let magnitude = exponent.unsigned_abs();
        format!("{trimmed}e{sign}{magnitude:02}")
    }
}
