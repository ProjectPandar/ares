//! Expat-compatible non-namespace XML validation and normalization for the
//! serde model/settings/relationships structures.

use std::borrow::Cow;
use std::collections::BTreeMap;

use quick_xml::{Reader, events::Event};

use super::super::model_xml::Mesh;
use super::XmlRole;

mod entities;
mod escape;
mod mesh;
mod normalizer;
mod output;
mod validate;

pub(crate) fn normalize<'a>(
    input: &'a [u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<Cow<'a, [u8]>, String> {
    normalize_with_meshes(input, role, backup_ids).map(|(bytes, _)| bytes)
}

pub(crate) fn normalize_with_meshes<'a>(
    input: &'a [u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<(Cow<'a, [u8]>, Vec<Mesh>), String> {
    match super::encoding::decode(input)? {
        Cow::Borrowed(bytes) => {
            let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
            let line = normalize_line_endings(text);
            reject_illegal_characters(line.as_ref())?;
            match line {
                Cow::Borrowed(text) => run(text, role, backup_ids, false),
                Cow::Owned(text) => {
                    let (result, meshes) = run(&text, role, backup_ids, false)?;
                    Ok((Cow::Owned(result.into_owned()), meshes))
                }
            }
        }
        Cow::Owned(bytes) => {
            let text = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
            let line = normalize_line_endings(text);
            reject_illegal_characters(line.as_ref())?;
            let (result, meshes) = run(line.as_ref(), role, backup_ids, false)?;
            Ok((Cow::Owned(result.into_owned()), meshes))
        }
    }
}

pub(crate) fn normalize_tolerant(input: &[u8], role: XmlRole) -> Vec<u8> {
    let Ok(decoded) = super::encoding::decode(input) else {
        return Vec::new();
    };
    let Ok(text) = std::str::from_utf8(decoded.as_ref()) else {
        return Vec::new();
    };
    let line = normalize_line_endings(text);
    let end = illegal_position(line.as_bytes()).unwrap_or(line.len());
    run(&line[..end], role, None, true)
        .map(|(bytes, _)| bytes.into_owned())
        .unwrap_or_default()
}

fn reject_illegal_characters(text: &str) -> Result<(), String> {
    match illegal_position(text.as_bytes()) {
        Some(position) => Err(format!("illegal XML character at byte {position}")),
        None => Ok(()),
    }
}

fn illegal_position(bytes: &[u8]) -> Option<usize> {
    for (index, &byte) in bytes.iter().enumerate() {
        if (byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r'))
            || (byte == 0xEF
                && bytes.get(index + 1) == Some(&0xBF)
                && matches!(bytes.get(index + 2), Some(&0xBE) | Some(&0xBF)))
        {
            return Some(index);
        }
    }
    None
}

fn run<'a>(
    text: &'a str,
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
    tolerant: bool,
) -> Result<(Cow<'a, [u8]>, Vec<Mesh>), String> {
    let direct_bytes = text.len();
    let source = text.as_bytes();
    let mut reader = Reader::from_str(text);
    reader.config_mut().allow_dangling_amp = false;
    reader.config_mut().check_comments = true;
    reader.config_mut().check_end_names = true;
    let mut normalizer = normalizer::Normalizer::new(role, backup_ids, direct_bytes, source);
    let mut events = 0usize;
    loop {
        events += 1;
        if events.is_multiple_of(1024) && crate::project::load::load_canceled() {
            return Err("canceled".to_owned());
        }
        let start = reader.buffer_position() as usize;
        let event = match reader.read_event() {
            Ok(event) => event,
            Err(_) if tolerant => break,
            Err(error) => return Err(error.to_string()),
        };
        let range = start..reader.buffer_position() as usize;
        let handled = match event {
            Event::Start(element) => normalizer
                .flush(false)
                .and_then(|()| normalizer.start(range.clone(), &element)),
            Event::Empty(element) => normalizer
                .flush(false)
                .and_then(|()| normalizer.empty(range.clone(), &element)),
            Event::End(element) => normalizer
                .flush(true)
                .and_then(|()| normalizer.end(range.clone(), &element)),
            Event::Text(value) => normalizer.text(range.clone(), value.as_ref()),
            Event::CData(value) => normalizer.cdata(range.clone(), value.as_ref()),
            Event::GeneralRef(reference) => normalizer.reference(range.clone(), reference.as_ref()),
            Event::Comment(_) | Event::PI(_) => {
                normalizer.ignored(range.clone());
                Ok(())
            }
            Event::DocType(value) => normalizer
                .flush(false)
                .and_then(|()| normalizer.doctype(range.clone(), value.as_ref())),
            Event::Decl(_) => Err("misplaced XML declaration".to_owned()),
            Event::Eof => match (tolerant, normalizer.flush(false)) {
                (_, Ok(())) => break,
                (true, Err(_)) => break,
                (false, Err(error)) => return Err(error),
            },
        };
        match (tolerant, handled) {
            (_, Ok(())) => {}
            (true, Err(_)) => break,
            (false, Err(error)) => return Err(error),
        }
    }
    if tolerant {
        Ok((Cow::Owned(normalizer.into_output()), Vec::new()))
    } else {
        normalizer.finish()
    }
}

fn normalize_line_endings(text: &str) -> Cow<'_, str> {
    if !text.as_bytes().contains(&b'\r') {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' {
            out.push(b'\n');
            if bytes.get(index + 1) == Some(&b'\n') {
                index += 1;
            }
        } else {
            out.push(bytes[index]);
        }
        index += 1;
    }
    Cow::Owned(String::from_utf8(out).expect("line ending edit keeps UTF-8"))
}
