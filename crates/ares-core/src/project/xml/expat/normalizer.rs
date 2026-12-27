use std::collections::BTreeMap;

use super::super::{
    XmlRole, attribute, element,
    expat::entities::{Entities, expand_attribute, expand_text, parse_doctype},
    model::ObjectBackup,
};

const WHITESPACE_MARKER: &str = "&#xE000;";

pub(super) struct Normalizer<'a> {
    role: XmlRole,
    backup_ids: Option<&'a mut BTreeMap<u32, i32>>,
    output: Vec<u8>,
    stack: Vec<Frame>,
    pending: Vec<u8>,
    root_seen: bool,
    root_closed: bool,
    resources_depth: Option<usize>,
    entities: Entities,
    doctype_seen: bool,
    seen_objects: std::collections::BTreeSet<u32>,
    direct_bytes: usize,
    expanded_bytes: usize,
}

struct Frame {
    keep: bool,
    name: Vec<u8>,
    object_id: Option<u32>,
}

#[derive(Default)]
struct ElementOrder {
    object_id: Option<u32>,
    item_object_id: Option<u32>,
    item_has_path: bool,
}

impl<'a> Normalizer<'a> {
    pub(super) fn new(
        role: XmlRole,
        backup_ids: Option<&'a mut BTreeMap<u32, i32>>,
        direct_bytes: usize,
        capacity: usize,
    ) -> Self {
        Self {
            role,
            backup_ids,
            output: Vec::with_capacity(capacity),
            stack: Vec::new(),
            pending: Vec::new(),
            root_seen: false,
            root_closed: false,
            resources_depth: None,
            entities: Entities::default(),
            doctype_seen: false,
            seen_objects: std::collections::BTreeSet::new(),
            direct_bytes,
            expanded_bytes: 0,
        }
    }

    pub(super) fn start(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
    ) -> Result<(), String> {
        let name = element.name();
        let depth = self.stack.len();
        self.open_depth(depth)?;
        validate_name(name.as_ref())?;
        let keep = depth == 0 || element::allows(self.role, name.as_ref());
        let (attrs, order) = self.attributes(element, name.as_ref(), depth)?;
        self.validate_order(name.as_ref(), &order)?;
        if keep {
            self.write_tag(b'<', name.as_ref(), &attrs, false);
        }
        if depth == 1 && name.as_ref() == b"resources" {
            self.resources_depth = Some(depth);
        }
        self.stack.push(Frame {
            keep,
            name: name.as_ref().to_vec(),
            object_id: order.object_id,
        });
        Ok(())
    }

    pub(super) fn empty(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
    ) -> Result<(), String> {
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
        let (attrs, order) = self.attributes(element, name.as_ref(), depth)?;
        self.validate_order(name.as_ref(), &order)?;
        if self.role == XmlRole::Model
            && name.as_ref() == b"object"
            && let Some(id) = order.object_id
        {
            self.seen_objects.insert(id);
        }
        if keep {
            self.write_tag(b'<', name.as_ref(), &attrs, true);
        }
        Ok(())
    }

    pub(super) fn end(&mut self, element: &quick_xml::events::BytesEnd<'_>) -> Result<(), String> {
        let frame = self.stack.pop().ok_or("unmatched closing element")?;
        let depth = self.stack.len();
        if self.resources_depth == Some(depth) {
            self.resources_depth = None;
        }
        if self.role == XmlRole::Model
            && frame.name == b"object"
            && let Some(id) = frame.object_id
        {
            self.seen_objects.insert(id);
        }
        if frame.keep {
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

    pub(super) fn text(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.windows(3).any(|window| window == b"]]>") {
            return Err("']]>' in character data".to_owned());
        }
        let expanded = expand_text(
            bytes,
            &self.entities,
            &mut self.expanded_bytes,
            self.direct_bytes,
        )?;
        self.pending.extend_from_slice(&expanded);
        Ok(())
    }

    pub(super) fn cdata(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            return Err("CDATA outside root element".to_owned());
        }
        self.pending.extend_from_slice(bytes);
        Ok(())
    }

    pub(super) fn reference(&mut self, name: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            return Err("reference outside root element".to_owned());
        }
        let mut raw = Vec::with_capacity(name.len() + 3);
        raw.push(b'&');
        raw.extend_from_slice(name);
        if !name.ends_with(b";") {
            raw.push(b';');
        }
        let expanded = expand_text(
            &raw,
            &self.entities,
            &mut self.expanded_bytes,
            self.direct_bytes,
        )?;
        self.pending.extend_from_slice(&expanded);
        Ok(())
    }

    pub(super) fn doctype(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.root_seen || self.doctype_seen {
            return Err("misplaced DOCTYPE".to_owned());
        }
        self.doctype_seen = true;
        parse_doctype(bytes, &mut self.entities)
    }

    pub(super) fn flush(&mut self, next_is_end: bool) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let bytes = std::mem::take(&mut self.pending);
        let whitespace = bytes
            .iter()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
        if self.stack.is_empty() {
            if whitespace {
                return Ok(());
            }
            if !self.root_seen || self.root_closed {
                return Err("text outside root element".to_owned());
            }
        }
        if whitespace
            && next_is_end
            && self.role == XmlRole::Model
            && self
                .stack
                .last()
                .is_some_and(|frame| frame.name == b"metadata")
        {
            self.output.extend_from_slice(WHITESPACE_MARKER.as_bytes());
            for byte in bytes {
                let reference = match byte {
                    b' ' => b"&#xE001;".as_slice(),
                    b'\t' => b"&#xE002;".as_slice(),
                    b'\n' => b"&#xE003;".as_slice(),
                    b'\r' => b"&#xE004;".as_slice(),
                    _ => unreachable!("pending text is whitespace only"),
                };
                self.output.extend_from_slice(reference);
            }
            return Ok(());
        }
        escape_text(&mut self.output, &bytes);
        Ok(())
    }

    pub(super) fn finish(self) -> Result<Vec<u8>, String> {
        if !self.root_seen || !self.root_closed || !self.stack.is_empty() {
            return Err("missing or unclosed root element".to_owned());
        }
        Ok(self.output)
    }

    fn validate_order(&self, element_name: &[u8], order: &ElementOrder) -> Result<(), String> {
        if self.role != XmlRole::Model || element_name != b"item" || order.item_has_path {
            return Ok(());
        }
        let id = order.item_object_id.unwrap_or(0);
        if !self.seen_objects.contains(&id) {
            return Err(format!("can not find object id {id} to builditem"));
        }
        Ok(())
    }

    fn attributes(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        element_name: &[u8],
        depth: usize,
    ) -> Result<(Vec<u8>, ElementOrder), String> {
        let capture = depth == 2
            && self.resources_depth.is_some()
            && element_name == b"object"
            && self.backup_ids.is_some();
        let mut object_backup = capture.then(ObjectBackup::default);
        let mut out = Vec::new();
        let mut order = ElementOrder::default();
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
                self.direct_bytes,
            )?;
            if self.role == XmlRole::Model {
                match element_name {
                    b"object" if name == b"id" => {
                        order.object_id = std::str::from_utf8(&value)
                            .ok()
                            .and_then(|text| text.trim().parse::<u32>().ok());
                    }
                    b"item" => {
                        if name == b"objectid" {
                            order.item_object_id = Some(
                                std::str::from_utf8(&value)
                                    .ok()
                                    .and_then(|text| text.trim().parse::<u32>().ok())
                                    .unwrap_or(0),
                            );
                        }
                        if name == b"xml:path" || name == b"p:path" {
                            order.item_has_path = true;
                        }
                    }
                    _ => {}
                }
            }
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
        Ok((out, order))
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
            b'\r' => out.extend_from_slice(b"&#13;"),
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
