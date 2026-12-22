use std::collections::BTreeMap;

use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};

use crate::{SliceError, Transform3d};

use super::ModelSettings;
use crate::project::numeric::atof;

mod types;
pub(crate) use types::{
    EmbossShape, EmbossStyle, EmbossStyleType, FontProp, HorizontalAlign, SvgFile,
    TextConfiguration, VerticalAlign,
};

#[derive(Default)]
pub(super) struct PartParametric {
    shape: Option<EmbossShape>,
    text: Option<TextConfiguration>,
}

pub(super) fn parse(input: &[u8]) -> Result<Vec<Vec<PartParametric>>, SliceError> {
    let mut reader = Reader::from_reader(input);
    let mut state = ParserState::default();
    loop {
        let event = reader.read_event().map_err(xml_error)?;
        match event {
            Event::Start(element) | Event::Empty(element) => state.start(&reader, &element)?,
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(state.payloads)
}

#[derive(Default)]
struct ParserState {
    payloads: Vec<Vec<PartParametric>>,
    current_object: Option<usize>,
    current_part: Option<usize>,
}

impl ParserState {
    fn start(
        &mut self,
        reader: &Reader<&[u8]>,
        element: &BytesStart<'_>,
    ) -> Result<(), SliceError> {
        match element.name().as_ref() {
            b"object" => self.start_object(),
            b"part" | b"volume" => self.start_part(),
            b"slic3rpe:shape" => {
                let attrs = decoded_attributes(reader, element)?;
                if let Some(payload) = self.current_payload() {
                    payload.shape = Some(read_emboss_shape(&attrs));
                }
            }
            b"slic3rpe:text" => {
                let attrs = decoded_attributes(reader, element)?;
                self.set_text(&attrs);
            }
            _ => {}
        }
        Ok(())
    }

    fn start_object(&mut self) {
        self.payloads.push(Vec::new());
        self.current_object = Some(self.payloads.len() - 1);
        self.current_part = None;
    }

    fn start_part(&mut self) {
        if let Some(object) = self.current_object {
            self.payloads[object].push(PartParametric::default());
            self.current_part = Some(self.payloads[object].len() - 1);
        }
    }

    fn current_payload(&mut self) -> Option<&mut PartParametric> {
        let object = self.current_object?;
        let part = self.current_part?;
        self.payloads.get_mut(object)?.get_mut(part)
    }

    fn set_text(&mut self, attrs: &[(String, String)]) {
        let Some(payload) = self.current_payload() else {
            return;
        };
        payload.text = Some(read_text_configuration(attrs));
        if payload.shape.is_none() {
            payload.shape = Some(read_old_shape(attrs));
        }
    }
}

pub(super) fn attach(
    settings: &mut ModelSettings,
    payloads: Vec<Vec<PartParametric>>,
    svg_files: &BTreeMap<String, Vec<u8>>,
) {
    for (object, raw_parts) in settings.objects.iter_mut().zip(payloads) {
        for (part, mut raw) in object.parts.iter_mut().zip(raw_parts) {
            if let Some(shape) = raw.shape.as_mut()
                && let Some(svg) = shape.svg_file.as_mut()
                && !svg.path_in_3mf.is_empty()
                && let Some(data) = svg_files.get(&svg.path_in_3mf)
            {
                svg.file_data = Some(data.clone());
            }
            part.emboss_shape = raw.shape.take();
            part.text_configuration = raw.text.take();
        }
    }
}

fn decoded_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<Vec<(String, String)>, SliceError> {
    let mut attrs = Vec::new();
    for attribute in element.attributes() {
        let attribute = attribute.map_err(xml_error)?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(xml_error)?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(xml_error)?
            .into_owned();
        attrs.push((key, value));
    }
    Ok(attrs)
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> &'a str {
    attrs
        .iter()
        .find(|(name, _)| name == key)
        .map_or("", |(_, value)| value.as_str())
}

fn read_emboss_shape(attrs: &[(String, String)]) -> EmbossShape {
    let mut depth = f64::from(parse_f32(attr(attrs, "depth")));
    // libslic3r.h:57,320 EPSILON = 1e-4; bbs_3mf.cpp:10177-10179.
    if (depth - 0.0).abs() < 1e-4 {
        depth = 10.0;
    }
    let transform = attr(attrs, "transform");
    EmbossShape {
        scale: f64::from(parse_f32(attr(attrs, "scale"))),
        is_healed: parse_int(attr(attrs, "unhealed")) != 1,
        depth,
        use_surface: parse_int(attr(attrs, "use_surface")) == 1,
        fix_3mf_tr: (!transform.is_empty()).then(|| parse_transform(transform)),
        svg_file: Some(SvgFile {
            path: attr(attrs, "filepath").to_owned(),
            path_in_3mf: attr(attrs, "filepath3mf").to_owned(),
            file_data: None,
        }),
    }
}

// bbs_3mf.cpp:10049-10068 leaves HealedExPolygons::is_healed uninitialized in
// upstream read_old. Do not port that UB: official and seeded Native runs both
// measured the stable synthesized result unhealed="1" (is_healed = false).
fn read_old_shape(attrs: &[(String, String)]) -> EmbossShape {
    let transform = attr(attrs, "transform");
    EmbossShape {
        scale: 1e-6,
        is_healed: false,
        depth: f64::from(parse_f32(attr(attrs, "depth"))),
        use_surface: parse_int(attr(attrs, "use_surface")) == 1,
        fix_3mf_tr: (!transform.is_empty()).then(|| parse_transform(transform)),
        svg_file: None,
    }
}

fn read_text_configuration(attrs: &[(String, String)]) -> TextConfiguration {
    let char_gap = parse_int(attr(attrs, "char_gap"));
    let line_gap = parse_int(attr(attrs, "line_gap"));
    let boldness = parse_f32(attr(attrs, "boldness"));
    let skew = parse_f32(attr(attrs, "skew"));
    let collection = parse_int(attr(attrs, "collection"));
    let horizontal = attr(attrs, "horizontal");
    let vertical = attr(attrs, "vertical");
    let type_name = attr(attrs, "font_descriptor_type");
    let kind = match type_name {
        "file_name" => EmbossStyleType::FilePath,
        "wxFontDescriptor_Windows" => EmbossStyleType::WxWinFontDescr,
        "wxFontDescriptor_Linux" => EmbossStyleType::WxLinFontDescr,
        "wxFontDescriptor_MacOsX" => EmbossStyleType::WxMacFontDescr,
        _ => EmbossStyleType::Undefined,
    };
    let optional = |key| {
        let value = attr(attrs, key);
        (!value.is_empty()).then(|| value.to_owned())
    };
    TextConfiguration {
        style: EmbossStyle {
            name: attr(attrs, "style_name").to_owned(),
            path: attr(attrs, "font_descriptor").to_owned(),
            kind,
            prop: FontProp {
                char_gap: (char_gap != 0).then_some(char_gap),
                line_gap: (line_gap != 0).then_some(line_gap),
                boldness: (boldness.abs() > f32::EPSILON).then_some(boldness),
                skew: (skew.abs() > f32::EPSILON).then_some(skew),
                collection_number: (collection > 0).then_some(collection as u32),
                per_glyph: parse_int(attr(attrs, "per_glyph")) == 1,
                align: (
                    read_horizontal_align(horizontal),
                    read_vertical_align(vertical),
                ),
                size_in_mm: parse_f32(attr(attrs, "line_height")),
                family: optional("family"),
                face_name: optional("face_name"),
                style: optional("style"),
                weight: optional("weight"),
            },
        },
        text: attr(attrs, "text").to_owned(),
    }
}

fn read_horizontal_align(text: &str) -> HorizontalAlign {
    if text.is_empty() {
        return HorizontalAlign::Center;
    }
    if let [digit @ b'0'..=b'9'] = text.as_bytes() {
        return match digit - b'0' {
            0 => HorizontalAlign::Left,
            1 => HorizontalAlign::Center,
            2 => HorizontalAlign::Right,
            _ => HorizontalAlign::Undefined,
        };
    }
    match text {
        "left" => HorizontalAlign::Left,
        "center" => HorizontalAlign::Center,
        "right" => HorizontalAlign::Right,
        _ => HorizontalAlign::Center,
    }
}

fn read_vertical_align(text: &str) -> VerticalAlign {
    if text.is_empty() {
        return VerticalAlign::Center;
    }
    if let [digit @ b'0'..=b'9'] = text.as_bytes() {
        return match digit - b'0' {
            0 => VerticalAlign::Top,
            1 => VerticalAlign::Center,
            2 => VerticalAlign::Bottom,
            _ => VerticalAlign::Undefined,
        };
    }
    match text {
        "top" => VerticalAlign::Top,
        "middle" => VerticalAlign::Center,
        "bottom" => VerticalAlign::Bottom,
        _ => VerticalAlign::Center,
    }
}

// bbs_3mf.cpp:552-558: boost::spirit::qi::int_ without a whitespace skipper.
fn parse_int(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let start = sign;
    let mut end = sign;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if end == start {
        return 0;
    }
    text[..end].parse().unwrap_or(0)
}

// fast_float::from_chars into float: parse a decimal prefix and leave trailing
// text unread; an invalid or absent value leaves the initial zero.
fn parse_f32(text: &str) -> f32 {
    let bytes = text.as_bytes();
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let unsigned = &text[sign..];
    if unsigned
        .get(..3)
        .is_some_and(|word| word.eq_ignore_ascii_case("inf") || word.eq_ignore_ascii_case("nan"))
    {
        return text[..sign + 3].parse().unwrap_or(0.0);
    }
    let mut end = sign;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let integer_digits = end - sign;
    let mut fraction_digits = 0;
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        let fraction_start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        fraction_digits = end - fraction_start;
    }
    if integer_digits == 0 && fraction_digits == 0 {
        return 0.0;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut exponent_end = end + 1;
        if matches!(bytes.get(exponent_end), Some(b'+' | b'-')) {
            exponent_end += 1;
        }
        let exponent_start = exponent_end;
        while bytes.get(exponent_end).is_some_and(u8::is_ascii_digit) {
            exponent_end += 1;
        }
        if exponent_end > exponent_start {
            end = exponent_end;
        }
    }
    text[..end].parse().unwrap_or(0.0)
}

// bbs_3mf.cpp:625-661 bbs_get_transform_from_3mf_specs_string.
fn parse_transform(text: &str) -> Transform3d {
    if text.is_empty() {
        return Transform3d::IDENTITY;
    }
    let mut tokens = text
        .starts_with(' ')
        .then_some("")
        .into_iter()
        .chain(text.split(' ').filter(|token| !token.is_empty()))
        .chain(text.ends_with(' ').then_some(""));
    let mut values = [0.0; 12];
    for value in &mut values {
        let Some(token) = tokens.next() else {
            return Transform3d::IDENTITY;
        };
        *value = atof(token);
    }
    if tokens.next().is_some() {
        return Transform3d::IDENTITY;
    }
    Transform3d::from_3mf_values(values)
}

fn xml_error(error: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project model settings XML: {error}"))
}
