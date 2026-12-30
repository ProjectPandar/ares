use quick_xml::{
    Error as QuickXmlError, Reader, XmlVersion,
    errors::{IllFormedError, SyntaxError},
    events::{BytesRef, BytesStart, Event},
};

use super::{AmfLoadError, AmfRead, context::Context, parse_error};

pub(super) fn parse_xml(
    input: &[u8],
    filename: &str,
    add_default_instances: bool,
) -> Result<AmfRead, AmfLoadError> {
    let input = input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input);
    let mut reader = Reader::from_reader(input);
    let mut buffer = Vec::new();
    let mut context = Context::new(filename, add_default_instances);
    let mut depth = 0usize;
    let mut root_seen = false;
    let mut root_closed = false;
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| xml_error(input, reader.error_position() as usize, &error))?;
        let line = line_at(input, reader.buffer_position() as usize);
        context.set_line(line);
        match event {
            Event::Start(start) => {
                if depth == 0 && root_seen {
                    return Err(parse_error(line, "junk after document element"));
                }
                root_seen |= depth == 0;
                let attrs = read_attributes(&reader, &start, line)?;
                context.start_element(start.name().as_ref(), &attrs)?;
                depth += 1;
            }
            Event::Empty(start) => {
                if depth == 0 && root_seen {
                    return Err(parse_error(line, "junk after document element"));
                }
                root_seen |= depth == 0;
                let attrs = read_attributes(&reader, &start, line)?;
                context.start_element(start.name().as_ref(), &attrs)?;
                context.end_element()?;
                if depth == 0 {
                    root_closed = true;
                }
            }
            Event::End(_) => {
                if depth == 0 {
                    return Err(parse_error(line, "not well-formed (invalid token)"));
                }
                depth -= 1;
                context.end_element()?;
                if depth == 0 {
                    root_closed = true;
                }
            }
            Event::Text(text) => {
                let text = text
                    .xml10_content()
                    .map_err(|_| parse_error(line, "not well-formed (invalid token)"))?;
                character_data(depth, &text, &mut context, line)?;
            }
            Event::CData(data) => {
                if depth == 0 {
                    return Err(parse_error(line, "not well-formed (invalid token)"));
                }
                let data = data
                    .xml10_content()
                    .map_err(|_| parse_error(line, "not well-formed (invalid token)"))?;
                context.characters(&data);
            }
            Event::GeneralRef(reference) => {
                if depth == 0 {
                    return Err(parse_error(line, "not well-formed (invalid token)"));
                }
                let resolved = resolve_reference(&reference, line)?;
                context.characters(&resolved);
            }
            Event::DocType(_) | Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {}
            Event::Eof => break,
        }
        buffer.clear();
    }
    if !root_seen || !root_closed || depth != 0 {
        return Err(parse_error(line_at(input, input.len()), "no element found"));
    }
    Ok(context.finish())
}

fn character_data(
    depth: usize,
    text: &str,
    context: &mut Context<'_>,
    line: usize,
) -> Result<(), AmfLoadError> {
    if depth == 0 {
        if text
            .bytes()
            .any(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            return Err(parse_error(line, "not well-formed (invalid token)"));
        }
    } else {
        context.characters(text);
    }
    Ok(())
}

fn read_attributes(
    reader: &Reader<&[u8]>,
    start: &BytesStart<'_>,
    line: usize,
) -> Result<Vec<(Vec<u8>, String)>, AmfLoadError> {
    let mut attributes = start.attributes();
    attributes.with_checks(true);
    let mut result = Vec::new();
    for attribute in attributes {
        let attribute =
            attribute.map_err(|_| parse_error(line, "not well-formed (invalid token)"))?;
        let key = attribute.key.as_ref().to_vec();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| parse_error(line, "not well-formed (invalid token)"))?
            .into_owned();
        result.push((key, value));
    }
    Ok(result)
}

pub(super) fn attr<'a>(attrs: &'a [(Vec<u8>, String)], name: &[u8]) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key.as_slice() == name)
        .map(|(_, value)| value.as_str())
}

fn resolve_reference(reference: &BytesRef<'_>, line: usize) -> Result<String, AmfLoadError> {
    if let Some(character) = reference
        .resolve_char_ref()
        .map_err(|_| parse_error(line, "not well-formed (invalid token)"))?
    {
        return Ok(character.to_string());
    }
    let name = std::str::from_utf8(reference.as_ref())
        .map_err(|_| parse_error(line, "not well-formed (invalid token)"))?;
    quick_xml::escape::resolve_predefined_entity(name)
        .map(str::to_owned)
        .ok_or_else(|| parse_error(line, "not well-formed (invalid token)"))
}

fn xml_error(input: &[u8], position: usize, error: &QuickXmlError) -> AmfLoadError {
    let detail = match error {
        QuickXmlError::Syntax(syntax) => match syntax {
            SyntaxError::UnclosedTag
            | SyntaxError::UnclosedPI
            | SyntaxError::UnclosedXmlDecl
            | SyntaxError::UnclosedComment
            | SyntaxError::UnclosedDoctype
            | SyntaxError::UnclosedCData
            | SyntaxError::UnclosedSingleQuotedAttributeValue
            | SyntaxError::UnclosedDoubleQuotedAttributeValue => "unclosed token",
            SyntaxError::InvalidBangMarkup => "not well-formed (invalid token)",
        },
        QuickXmlError::IllFormed(IllFormedError::MissingEndTag(_)) => "no element found",
        QuickXmlError::IllFormed(IllFormedError::MismatchedEndTag { .. }) => "mismatched tag",
        _ => "not well-formed (invalid token)",
    };
    parse_error(line_at(input, position), detail)
}

fn line_at(input: &[u8], position: usize) -> usize {
    let end = position.min(input.len());
    1 + input[..end].iter().filter(|&&byte| byte == b'\n').count()
}

fn skip_space(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
    {
        index += 1;
    }
    index
}

/// C `atof` over the decimal prefix (all AMF numbers are decimal).
pub(super) fn c_atof(text: &str) -> f64 {
    let bytes = text.as_bytes();
    let start = skip_space(bytes, 0);
    let mut end = start;
    if end < bytes.len() && matches!(bytes[end], b'+' | b'-') {
        end += 1;
    }
    let mut digits = 0usize;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
        digits += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    if end < bytes.len() && matches!(bytes[end], b'e' | b'E') {
        let mut probe = end + 1;
        if probe < bytes.len() && matches!(bytes[probe], b'+' | b'-') {
            probe += 1;
        }
        let exponent_digits = probe;
        while probe < bytes.len() && bytes[probe].is_ascii_digit() {
            probe += 1;
        }
        if probe > exponent_digits {
            end = probe;
        }
    }
    text[start..end].parse::<f64>().unwrap_or(0.0)
}

/// C `atoi` over the decimal prefix.
pub(super) fn c_atoi(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut index = skip_space(bytes, 0);
    let mut sign = 1i64;
    if index < bytes.len() && matches!(bytes[index], b'+' | b'-') {
        if bytes[index] == b'-' {
            sign = -1;
        }
        index += 1;
    }
    let start = index;
    let mut value = 0i64;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(bytes[index] - b'0'));
        index += 1;
    }
    if index == start {
        return 0;
    }
    (sign * value) as i32
}
