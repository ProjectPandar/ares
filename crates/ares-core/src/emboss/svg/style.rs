//! nanosvg attribute, unit and style parsing (`nanosvg.h:1479-1925`).

use super::transform::{Transform, parse_transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgFillRule {
    NonZero,
    EvenOdd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgLineJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgLineCap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgPaintType {
    Undefined,
    None,
    Color,
    LinearGradient,
    RadialGradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SvgPaint {
    pub kind: SvgPaintType,
}

impl SvgPaint {
    pub const NONE: Self = Self {
        kind: SvgPaintType::None,
    };
    pub const COLOR: Self = Self {
        kind: SvgPaintType::Color,
    };
    pub const UNDEFINED: Self = Self {
        kind: SvgPaintType::Undefined,
    };
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Attr {
    pub id: String,
    pub xform: Transform,
    pub opacity: f32,
    pub fill_opacity: f32,
    pub stroke_opacity: f32,
    pub fill_gradient: String,
    pub stroke_gradient: String,
    pub stroke_width: f32,
    pub stroke_dash_offset: f32,
    pub stroke_dash_array: Vec<f32>,
    pub stroke_line_join: SvgLineJoin,
    pub stroke_line_cap: SvgLineCap,
    pub miter_limit: f32,
    pub fill_rule: SvgFillRule,
    pub font_size: f32,
    pub stop_opacity: f32,
    pub stop_offset: f32,
    pub has_fill: u8,
    pub has_stroke: u8,
    pub visible: bool,
}

impl Default for Attr {
    fn default() -> Self {
        Self {
            id: String::new(),
            xform: Transform::IDENTITY,
            opacity: 1.0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            fill_gradient: String::new(),
            stroke_gradient: String::new(),
            stroke_width: 1.0,
            stroke_dash_offset: 0.0,
            stroke_dash_array: Vec::new(),
            stroke_line_join: SvgLineJoin::Miter,
            stroke_line_cap: SvgLineCap::Butt,
            miter_limit: 4.0,
            fill_rule: SvgFillRule::NonZero,
            font_size: 0.0,
            stop_opacity: 1.0,
            stop_offset: 0.0,
            has_fill: 1,
            has_stroke: 0,
            visible: true,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct UnitsCtx {
    pub orig_x: f32,
    pub orig_y: f32,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub dpi: f32,
}

impl UnitsCtx {
    pub fn actual_length(self) -> f32 {
        (self.width * self.width + self.height * self.height).sqrt() / 2.0_f32.sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Units {
    User,
    Px,
    Pt,
    Pc,
    Mm,
    Cm,
    In,
    Percent,
    Em,
    Ex,
}

fn parse_units(units: &str) -> Units {
    match units.as_bytes() {
        [b'p', b'x', ..] => Units::Px,
        [b'p', b't', ..] => Units::Pt,
        [b'p', b'c', ..] => Units::Pc,
        [b'm', b'm', ..] => Units::Mm,
        [b'c', b'm', ..] => Units::Cm,
        [b'i', b'n', ..] => Units::In,
        [b'%', ..] => Units::Percent,
        [b'e', b'm', ..] => Units::Em,
        [b'e', b'x', ..] => Units::Ex,
        _ => Units::User,
    }
}

fn is_digit(byte: u8) -> bool {
    byte.is_ascii_digit()
}

/// `nsvg__parseNumber` (`nanosvg.h:1157-1198`): number text and the rest of the string.
pub(super) fn parse_number(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    let mut index = 0;
    if matches!(bytes.first(), Some(b'-' | b'+')) {
        index += 1;
    }
    while index < bytes.len() && is_digit(bytes[index]) {
        index += 1;
    }
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        while index < bytes.len() && is_digit(bytes[index]) {
            index += 1;
        }
    }
    if matches!(bytes.get(index), Some(b'e' | b'E'))
        && !matches!(bytes.get(index + 1), Some(b'm' | b'x'))
    {
        index += 1;
        if matches!(bytes.get(index), Some(b'-' | b'+')) {
            index += 1;
        }
        while index < bytes.len() && is_digit(bytes[index]) {
            index += 1;
        }
    }
    (&s[..index], &s[index..])
}

pub(super) fn atof(s: &str) -> f32 {
    s.trim().parse::<f64>().unwrap_or(0.0) as f32
}

fn convert_to_pixels(ctx: UnitsCtx, value: f32, units: Units, orig: f32, length: f32) -> f32 {
    match units {
        Units::User | Units::Px => value,
        Units::Pt => value / 72.0 * ctx.dpi,
        Units::Pc => value / 6.0 * ctx.dpi,
        Units::Mm => value / 25.4 * ctx.dpi,
        Units::Cm => value / 2.54 * ctx.dpi,
        Units::In => value * ctx.dpi,
        Units::Em => value * ctx.font_size,
        Units::Ex => value * ctx.font_size * 0.52,
        Units::Percent => orig + value / 100.0 * length,
    }
}

fn parse_coordinate_raw(s: &str) -> (f32, Units) {
    let (number, rest) = parse_number(s);
    let unit_text: String = rest
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic() || *ch == '%')
        .collect();
    (atof(number), parse_units(&unit_text))
}

pub(super) fn parse_coordinate(ctx: UnitsCtx, s: &str, orig: f32, length: f32) -> f32 {
    let (value, units) = parse_coordinate_raw(s);
    convert_to_pixels(ctx, value, units, orig, length)
}

fn parse_opacity(s: &str) -> f32 {
    atof(s).clamp(0.0, 1.0)
}

fn parse_miter_limit(s: &str) -> f32 {
    atof(s).max(0.0)
}

fn parse_url(value: &str) -> String {
    let mut s = value.get(4..).unwrap_or("");
    if let Some(rest) = s.strip_prefix('#') {
        s = rest;
    }
    s.chars().take_while(|ch| *ch != ')').take(63).collect()
}

fn parse_line_cap(s: &str) -> SvgLineCap {
    match s {
        "round" => SvgLineCap::Round,
        "square" => SvgLineCap::Square,
        _ => SvgLineCap::Butt,
    }
}

fn parse_line_join(s: &str) -> SvgLineJoin {
    match s {
        "round" => SvgLineJoin::Round,
        "bevel" => SvgLineJoin::Bevel,
        _ => SvgLineJoin::Miter,
    }
}

fn parse_fill_rule(s: &str) -> SvgFillRule {
    if s == "evenodd" {
        SvgFillRule::EvenOdd
    } else {
        SvgFillRule::NonZero
    }
}

fn parse_dash_array(ctx: UnitsCtx, value: &str) -> Vec<f32> {
    if value.starts_with('n') {
        return Vec::new();
    }
    let mut result = Vec::new();
    for item in value
        .split(|ch: char| ch == ',' || ch.is_ascii_whitespace())
        .filter(|item| !item.is_empty())
    {
        if result.len() >= 8 {
            break;
        }
        result.push(parse_coordinate(ctx, item, 0.0, ctx.actual_length()).abs());
    }
    if result.iter().sum::<f32>() <= 1e-6 {
        result.clear();
    }
    result
}

pub(super) fn parse_attr(attr: &mut Attr, name: &str, value: &str, ctx: UnitsCtx) -> bool {
    match name {
        "style" => parse_style(attr, value, ctx),
        "display" => {
            if value == "none" {
                attr.visible = false;
            }
        }
        "fill" => {
            if value == "none" {
                attr.has_fill = 0;
            } else if value.starts_with("url(") {
                attr.has_fill = 2;
                attr.fill_gradient = parse_url(value);
            } else {
                attr.has_fill = 1;
            }
        }
        "opacity" => attr.opacity = parse_opacity(value),
        "fill-opacity" => attr.fill_opacity = parse_opacity(value),
        "stroke" => {
            if value == "none" {
                attr.has_stroke = 0;
            } else if value.starts_with("url(") {
                attr.has_stroke = 2;
                attr.stroke_gradient = parse_url(value);
            } else {
                attr.has_stroke = 1;
            }
        }
        "stroke-width" => {
            attr.stroke_width = parse_coordinate(ctx, value, 0.0, ctx.actual_length())
        }
        "stroke-dasharray" => attr.stroke_dash_array = parse_dash_array(ctx, value),
        "stroke-dashoffset" => {
            attr.stroke_dash_offset = parse_coordinate(ctx, value, 0.0, ctx.actual_length())
        }
        "stroke-opacity" => attr.stroke_opacity = parse_opacity(value),
        "stroke-linecap" => attr.stroke_line_cap = parse_line_cap(value),
        "stroke-linejoin" => attr.stroke_line_join = parse_line_join(value),
        "stroke-miterlimit" => attr.miter_limit = parse_miter_limit(value),
        "fill-rule" => attr.fill_rule = parse_fill_rule(value),
        "font-size" => attr.font_size = parse_coordinate(ctx, value, 0.0, ctx.actual_length()),
        "transform" => {
            let xform = parse_transform(value);
            attr.xform.premultiply(&xform);
        }
        "stop-opacity" => attr.stop_opacity = parse_opacity(value),
        "offset" => attr.stop_offset = parse_coordinate(ctx, value, 0.0, 1.0),
        "id" => attr.id = value.chars().take(63).collect(),
        "stop-color" => {}
        _ => return false,
    }
    true
}

fn parse_style(attr: &mut Attr, value: &str, ctx: UnitsCtx) {
    for declaration in value.split(';') {
        let Some((name, val)) = declaration.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let val = val.trim();
        if !name.is_empty() {
            parse_attr(attr, name, val, ctx);
        }
    }
}

pub(super) fn parse_attribs(attr: &mut Attr, attributes: &[(String, String)], ctx: UnitsCtx) {
    for (name, value) in attributes {
        parse_attr(attr, name, value, ctx);
    }
}

pub(super) fn convert_unit_to_pixels(units: &str, dpi: f32) -> f32 {
    convert_to_pixels(
        UnitsCtx {
            orig_x: 0.0,
            orig_y: 0.0,
            width: 0.0,
            height: 0.0,
            font_size: 0.0,
            dpi,
        },
        1.0,
        parse_units(units),
        0.0,
        1.0,
    )
}
