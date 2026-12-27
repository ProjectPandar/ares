//! Expat-compatible non-namespace XML validation and normalization for the
//! serde model/settings/relationships structures.

use std::collections::BTreeMap;

use quick_xml::{Reader, events::Event};

use super::{
    XmlRole, attribute, element, encoding,
    expat::entities::{Entities, expand_attribute, expand_text, parse_doctype},
    model::ObjectBackup,
};

mod entities;

pub(crate) fn normalize(
    input: &[u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<Vec<u8>, String> {
    let decoded = encoding::decode(input)?;
    let text = std::str::from_utf8(decoded.as_ref()).map_err(|error| error.to_string())?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().allow_dangling_amp = false;
    reader.config_mut().check_comments = true;
    reader.config_mut().check_end_names = true;
    let mut normalizer = Normalizer {
        role,
        backup_ids,
        output: Vec::with_capacity(decoded.len()),
        stack: Vec::new(),
        root_seen: false,
        root_closed: false,
        resources_depth: None,
        entities: Entities::default(),
        doctype_seen: false,
        limit: text.len().saturating_mul(100).max(1_000_000),
        expanded_bytes: 0,
    };
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| error.to_string())?;
        match event {
            Event::Start(element) => normalizer.start(&element)?,
            Event::Empty(element) => normalizer.empty(&element)?,
            Event::End(element) => normalizer.end(&element)?,
            Event::Text(value) => normalizer.text(value.as_ref())?,
            Event::CData(value) => normalizer.cdata(value.as_ref())?,
            Event::GeneralRef(reference) => normalizer.reference(reference.as_ref())?,
            Event::Comment(_) | Event::PI(_) => {}
            Event::DocType(value) => normalizer.doctype(value.as_ref())?,
            Event::Decl(_) => return Err("misplaced XML declaration".to_owned()),
            Event::Eof => break,
        }
    }
    normalizer.finish()
}

struct Normalizer<'a> {
    role: XmlRole,
    backup_ids: Option<&'a mut BTreeMap<u32, i32>>,
    output: Vec<u8>,
    stack: Vec<bool>,
    root_seen: bool,
    root_closed: bool,
    resources_depth: Option<usize>,
    entities: Entities,
    doctype_seen: bool,
    limit: usize,
    expanded_bytes: usize,
}

impl Normalizer<'_> {
    fn start(&mut self, element: &quick_xml::events::BytesStart<'_>) -> Result<(), String> {
        let name = element.name();
        let depth = self.stack.len();
        self.open_depth(depth)?;
        validate_name(name.as_ref())?;
        let keep = depth == 0 || element::allows(self.role, name.as_ref());
        let attrs = self.attributes(element, name.as_ref(), depth)?;
        if keep {
            self.write_tag(b'<', name.as_ref(), &attrs, false);
        }
        if depth == 1 && name.as_ref() == b"resources" {
            self.resources_depth = Some(depth);
        }
        self.stack.push(keep);
        Ok(())
    }

    fn empty(&mut self, element: &quick_xml::events::BytesStart<'_>) -> Result<(), String> {
        let name = element.name();
        let depth = self.stack.len();
        if depth == 0 {
            if self.root_seen || self.root_closed {
                return Err("multiple root elements".to_owned());
            }
            self.root_seen = true;
            self.root_closed = true;
        }
        if depth > 0 && self.root_closed {
            return Err("content after root element".to_owned());
        }
        validate_name(name.as_ref())?;
        let keep = depth == 0 || element::allows(self.role, name.as_ref());
        let attrs = self.attributes(element, name.as_ref(), depth)?;
        if keep {
            self.write_tag(b'<', name.as_ref(), &attrs, true);
        }
        Ok(())
    }

    fn end(&mut self, element: &quick_xml::events::BytesEnd<'_>) -> Result<(), String> {
        let keep = self.stack.pop().ok_or("unmatched closing element")?;
        let depth = self.stack.len();
        if self.resources_depth == Some(depth) {
            self.resources_depth = None;
        }
        if keep {
            self.output.extend_from_slice(b"</");
            self.output.extend_from_slice(element.name().as_ref());
            self.output.push(b'>');
        }
        if depth == 0 {
            self.root_closed = true;
        }
        Ok(())
    }

    fn open_depth(&mut self, depth: usize) -> Result<(), String> {
        if depth == 0 {
            if self.root_seen || self.root_closed {
                return Err("multiple root elements".to_owned());
            }
            self.root_seen = true;
        }
        if self.root_closed {
            return Err("content after root element".to_owned());
        }
        Ok(())
    }

    fn text(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            let whitespace = bytes
                .iter()
                .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
            if whitespace {
                return Ok(());
            }
            if !self.root_seen || self.root_closed {
                return Err("text outside root element".to_owned());
            }
        }
        let expanded = expand_text(bytes, &self.entities, &mut self.expanded_bytes, self.limit)?;
        escape_text(&mut self.output, &expanded);
        Ok(())
    }

    fn cdata(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            return Err("CDATA outside root element".to_owned());
        }
        escape_text(&mut self.output, bytes);
        Ok(())
    }

    fn reference(&mut self, name: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            return Err("reference outside root element".to_owned());
        }
        let mut raw = Vec::with_capacity(name.len() + 2);
        raw.push(b'&');
        raw.extend_from_slice(name);
        raw.push(b';');
        let expanded = expand_text(&raw, &self.entities, &mut self.expanded_bytes, self.limit)?;
        escape_text(&mut self.output, &expanded);
        Ok(())
    }

    fn doctype(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.root_seen || self.doctype_seen {
            return Err("misplaced DOCTYPE".to_owned());
        }
        self.doctype_seen = true;
        parse_doctype(bytes, &mut self.entities)
    }

    fn finish(self) -> Result<Vec<u8>, String> {
        if !self.root_seen || !self.root_closed || !self.stack.is_empty() {
            return Err("missing or unclosed root element".to_owned());
        }
        Ok(self.output)
    }

    fn attributes(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        element_name: &[u8],
        depth: usize,
    ) -> Result<Vec<u8>, String> {
        let capture = depth == 2
            && self.resources_depth.is_some()
            && element_name == b"object"
            && self.backup_ids.is_some();
        let mut object_backup = capture.then(ObjectBackup::default);
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut attributes = element.attributes();
        attributes.with_checks(false);
        for attribute in attributes {
            let attribute = attribute.map_err(|error| error.to_string())?;
            let name = attribute.key.as_ref();
            validate_attribute_name(name)?;
            if !seen.insert(name.to_vec()) {
                return Err("duplicate attribute".to_owned());
            }
            if attribute.value.contains(&b'<') {
                return Err("less-than in attribute value".to_owned());
            }
            let value = expand_attribute(
                attribute.value.as_ref(),
                &self.entities,
                &mut self.expanded_bytes,
                self.limit,
            )?;
            if let Some(backup) = &mut object_backup {
                backup.attribute(name, &String::from_utf8_lossy(&value));
            }
            if let Some(output_name) = self.attribute_name(element_name, name) {
                out.push(b' ');
                out.extend_from_slice(output_name);
                out.extend_from_slice(b"=\"");
                escape_attribute(&mut out, &value);
                out.push(b'"');
            }
        }
        if let (Some(backup), Some(ids)) = (object_backup, self.backup_ids.as_deref_mut())
            && let Some((id, backup_id)) = backup.finish()
        {
            ids.insert(id, backup_id);
        }
        Ok(out)
    }

    fn attribute_name<'b>(&self, element_name: &[u8], name: &'b [u8]) -> Option<&'b [u8]> {
        if self.role == XmlRole::Model
            && matches!(element_name, b"component" | b"item")
            && name == b"p:path"
        {
            return Some(b"xml:path");
        }
        if name == b"xmlns" || name.starts_with(b"xmlns:") || !name.contains(&b':') {
            Some(name)
        } else {
            None
        }
    }

    fn write_tag(&mut self, open: u8, name: &[u8], attrs: &[u8], self_closing: bool) {
        self.output.push(open);
        self.output.extend_from_slice(name);
        self.output.extend_from_slice(attrs);
        self.output
            .extend_from_slice(if self_closing { b"/>" } else { b">" });
    }
}

fn validate_name(name: &[u8]) -> Result<(), String> {
    let name = std::str::from_utf8(name).map_err(|error| error.to_string())?;
    if !attribute::is_xml_name(name) {
        return Err("invalid XML name".to_owned());
    }
    Ok(())
}

fn validate_attribute_name(name: &[u8]) -> Result<(), String> {
    let name = std::str::from_utf8(name).map_err(|error| error.to_string())?;
    if !attribute::is_xml_name(name) {
        return Err("invalid attribute name".to_owned());
    }
    Ok(())
}

fn escape_text(out: &mut Vec<u8>, bytes: &[u8]) {
    for &byte in bytes {
        match byte {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            _ => out.push(byte),
        }
    }
}

fn escape_attribute(out: &mut Vec<u8>, bytes: &[u8]) {
    for &byte in bytes {
        match byte {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\n' => out.extend_from_slice(b"&#10;"),
            b'\r' => out.extend_from_slice(b"&#13;"),
            b'\t' => out.extend_from_slice(b"&#9;"),
            _ => out.push(byte),
        }
    }
}
