//! Expat-compatible non-namespace XML validation and normalization for the
//! serde model/settings/relationships structures.

use std::borrow::Cow;
use std::collections::BTreeMap;

use quick_xml::{Reader, events::Event};

use super::XmlRole;

mod entities;
mod normalizer;

pub(crate) fn normalize(
    input: &[u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<Vec<u8>, String> {
    let decoded = super::encoding::decode(input)?;
    let text = std::str::from_utf8(decoded.as_ref()).map_err(|error| error.to_string())?;
    let text = normalize_line_endings(text);
    let direct_bytes = text.len();
    let mut reader = Reader::from_str(text.as_ref());
    reader.config_mut().allow_dangling_amp = false;
    reader.config_mut().check_comments = true;
    reader.config_mut().check_end_names = true;
    let mut normalizer = normalizer::Normalizer::new(role, backup_ids, direct_bytes, decoded.len());
    loop {
        let event = reader.read_event().map_err(|error| error.to_string())?;
        match event {
            Event::Start(element) => {
                normalizer.flush(false)?;
                normalizer.start(&element)?;
            }
            Event::Empty(element) => {
                normalizer.flush(false)?;
                normalizer.empty(&element)?;
            }
            Event::End(element) => {
                normalizer.flush(true)?;
                normalizer.end(&element)?;
            }
            Event::Text(value) => normalizer.text(value.as_ref())?,
            Event::CData(value) => normalizer.cdata(value.as_ref())?,
            Event::GeneralRef(reference) => normalizer.reference(reference.as_ref())?,
            Event::Comment(_) | Event::PI(_) => {}
            Event::DocType(value) => {
                normalizer.flush(false)?;
                normalizer.doctype(value.as_ref())?;
            }
            Event::Decl(_) => return Err("misplaced XML declaration".to_owned()),
            Event::Eof => {
                normalizer.flush(false)?;
                break;
            }
        }
    }
    normalizer.finish()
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
