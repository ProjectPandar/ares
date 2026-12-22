use std::fmt::Write;

use super::super::geometry::Part;
use super::stream_number;
use crate::Point3d;
use crate::Transform3d;
use crate::project::model_settings::parametric::{
    EmbossShape, EmbossStyleType, HorizontalAlign, TextConfiguration, VerticalAlign,
};

pub(super) fn write(out: &mut String, part: &Part) {
    if let Some(shape) = &part.emboss_shape {
        write_shape(out, shape, part);
    }
    if let Some(text) = &part.text_configuration {
        write_text(out, text);
    }
}

fn write_shape(out: &mut String, shape: &EmbossShape, part: &Part) {
    out.push_str("   <slic3rpe:shape ");
    if let Some(svg) = &shape.svg_file
        && !svg.path_in_3mf.is_empty()
    {
        if !svg.path.is_empty() {
            let path = svg
                .path
                .rsplit_once(['/', '\\'])
                .map_or(svg.path.as_str(), |(_, name)| name);
            let escaped = escape_attribute(&escape_xml(path));
            write!(out, "filepath=\"{escaped}\" ").unwrap();
        }
        write!(
            out,
            "filepath3mf=\"{}\" ",
            escape_attribute(&svg.path_in_3mf)
        )
        .unwrap();
    }
    write!(out, "scale=\"{}\" ", stream_number(shape.scale, 17)).unwrap();
    if !shape.is_healed {
        out.push_str("unhealed=\"1\" ");
    }
    write!(out, "depth=\"{}\" ", stream_number(shape.depth, 17)).unwrap();
    if shape.use_surface {
        out.push_str("use_surface=\"1\" ");
    }
    let fix = create_fix(shape.fix_3mf_tr, part);
    out.push_str("transform=\"");
    let column_major = fix.to_column_major();
    for column in 0..4 {
        for row in 0..3 {
            if column != 0 || row != 0 {
                out.push(' ');
            }
            write!(out, "{}", stream_number(column_major[column * 4 + row], 17)).unwrap();
        }
    }
    out.push_str("\" />\n");
}

fn write_text(out: &mut String, text: &TextConfiguration) {
    out.push_str("   <slic3rpe:text ");
    write!(out, "text=\"{}\" ", escape_attribute(&text.text)).unwrap();
    let style = &text.style;
    write!(
        out,
        "style_name=\"{}\" font_descriptor=\"{}\" font_descriptor_type=\"{}\" ",
        escape_attribute(&style.name),
        escape_attribute(&style.path),
        style_type(style.kind)
    )
    .unwrap();
    let prop = &style.prop;
    if let Some(value) = prop.char_gap {
        write!(out, "char_gap=\"{value}\" ").unwrap();
    }
    if let Some(value) = prop.line_gap {
        write!(out, "line_gap=\"{value}\" ").unwrap();
    }
    write!(
        out,
        "line_height=\"{}\" ",
        stream_number(f64::from(prop.size_in_mm), 17)
    )
    .unwrap();
    write_float(out, "boldness", prop.boldness);
    write_float(out, "skew", prop.skew);
    if prop.per_glyph {
        out.push_str("per_glyph=\"1\" ");
    }
    write!(
        out,
        "horizontal=\"{}\" vertical=\"{}\" ",
        horizontal(prop.align.0),
        vertical(prop.align.1)
    )
    .unwrap();
    if let Some(value) = prop.collection_number {
        write!(out, "collection=\"{value}\" ").unwrap();
    }
    write_raw(out, "family", prop.family.as_deref());
    write_raw(out, "face_name", prop.face_name.as_deref());
    write_raw(out, "style", prop.style.as_deref());
    write_raw(out, "weight", prop.weight.as_deref());
    out.push_str("/>\n");
}

fn write_float(out: &mut String, key: &str, value: Option<f32>) {
    if let Some(value) = value {
        write!(out, "{key}=\"{}\" ", stream_number(f64::from(value), 17)).unwrap();
    }
}

fn write_raw(out: &mut String, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        write!(out, "{key}=\"{value}\" ").unwrap();
    }
}

fn style_type(kind: EmbossStyleType) -> &'static str {
    match kind {
        EmbossStyleType::Undefined => "undefined",
        EmbossStyleType::FilePath => "file_name",
        EmbossStyleType::WxWinFontDescr => "wxFontDescriptor_Windows",
        EmbossStyleType::WxLinFontDescr => "wxFontDescriptor_Linux",
        EmbossStyleType::WxMacFontDescr => "wxFontDescriptor_MacOsX",
    }
}

fn horizontal(align: HorizontalAlign) -> &'static str {
    match align {
        HorizontalAlign::Left => "left",
        HorizontalAlign::Center => "center",
        HorizontalAlign::Right => "right",
        HorizontalAlign::Undefined => "undefined",
    }
}

fn vertical(align: VerticalAlign) -> &'static str {
    match align {
        VerticalAlign::Top => "top",
        VerticalAlign::Center => "middle",
        VerticalAlign::Bottom => "bottom",
        VerticalAlign::Undefined => "undefined",
    }
}

fn create_fix(prev: Option<Transform3d>, part: &Part) -> Transform3d {
    let Some(first) = part.mesh.vertices.first() else {
        return prev.unwrap_or(Transform3d::IDENTITY);
    };
    let mut min = first.map(f64::from);
    let mut max = min;
    for vertex in &part.mesh.vertices {
        for index in 0..3 {
            let value = f64::from(vertex[index]);
            min[index] = min[index].min(value);
            max[index] = max[index].max(value);
        }
    }
    let center = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    let fix = Transform3d::IDENTITY.pretranslated(Point3d::new(center[0], center[1], center[2]));
    match prev {
        None => fix,
        Some(previous) if approx_identity(fix, 1e-5) => previous,
        Some(previous) => previous.then(fix),
    }
}

fn approx_identity(transform: Transform3d, precision: f64) -> bool {
    let (norm, distance) = transform
        .as_matrix()
        .iter()
        .flatten()
        .zip(Transform3d::IDENTITY.as_matrix().iter().flatten())
        .fold((0.0, 0.0), |(norm, distance), (value, identity)| {
            let delta = value - identity;
            (norm + value * value, distance + delta * delta)
        });
    distance <= precision * precision * norm.min(4.0)
}

fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_attribute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '\r' => out.push_str("&#xD;"),
            '\n' => out.push_str("&#xA;"),
            '\t' => out.push_str("&#x9;"),
            _ => out.push(ch),
        }
    }
    out
}
