//! One-pass streaming model XML validation and event delivery (Expat rules).

use std::collections::BTreeMap;
use std::io::{BufReader, Read};

use quick_xml::{Reader, events::Event};

use super::super::{
    XmlRole, element,
    expat::{
        entities::{Entities, expand_attribute, expand_text, parse_doctype},
        escape::escape_text,
        validate::{Frame, validate_attribute_name, validate_name},
    },
    model::ObjectBackup,
};

pub(crate) enum StreamError {
    Xml(String),
    Sink(String),
}

pub(crate) type XmlAttrs = Vec<(Vec<u8>, Vec<u8>)>;

pub(crate) trait XmlSink {
    fn start(&mut self, name: &[u8], attrs: &XmlAttrs) -> Result<(), String>;
    fn empty(&mut self, name: &[u8], attrs: &XmlAttrs) -> Result<(), String>;
    fn end(&mut self, name: &[u8]) -> Result<(), String>;
    fn text(&mut self, bytes: &[u8]) -> Result<(), String>;
}

const WHITESPACE_MARKER: &str = "&#xE000;";

struct StreamNormalizer<'a, 'b> {
    role: XmlRole,
    backup_ids: Option<&'b mut BTreeMap<u32, i32>>,
    stack: Vec<Frame>,
    pending: Vec<u8>,
    root_seen: bool,
    root_closed: bool,
    resources_depth: Option<usize>,
    entities: Entities,
    doctype_seen: bool,
    direct_bytes: usize,
    expanded_bytes: usize,
    sink_error: Option<String>,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<'a, 'b> StreamNormalizer<'a, 'b> {
    fn new(
        role: XmlRole,
        backup_ids: Option<&'b mut BTreeMap<u32, i32>>,
        direct_bytes: usize,
    ) -> Self {
        Self {
            role,
            backup_ids,
            stack: Vec::new(),
            pending: Vec::new(),
            root_seen: false,
            root_closed: false,
            resources_depth: None,
            entities: Entities::default(),
            doctype_seen: false,
            direct_bytes,
            expanded_bytes: 0,
            sink_error: None,
            _marker: std::marker::PhantomData,
        }
    }

    fn sink_call(&mut self, result: Result<(), String>) {
        if self.sink_error.is_none()
            && let Err(error) = result
        {
            self.sink_error = Some(error);
        }
    }

    fn attributes(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        element_name: &[u8],
        depth: usize,
    ) -> Result<XmlAttrs, String> {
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
                self.direct_bytes,
            )?;
            if let Some(backup) = &mut object_backup {
                backup.attribute(name, &String::from_utf8_lossy(&value));
            }
            if let Some(output_name) = self.attribute_name(element_name, name) {
                out.push((output_name.to_vec(), value));
            }
        }
        if let (Some(backup), Some(ids)) = (object_backup, self.backup_ids.as_deref_mut())
            && let Some((id, backup_id)) = backup.finish()
        {
            ids.insert(id, backup_id);
        }
        Ok(out)
    }

    fn attribute_name<'n>(&self, element_name: &[u8], name: &'n [u8]) -> Option<&'n [u8]> {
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

    fn start(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        sink: &mut dyn XmlSink,
    ) -> Result<(), String> {
        self.flush(false, sink)?;
        let name = element.name();
        let depth = self.stack.len();
        self.open_depth(depth)?;
        validate_name(name.as_ref())?;
        let keep = depth == 0 || element::allows(self.role, name.as_ref());
        let attrs = self.attributes(element, name.as_ref(), depth)?;
        if keep {
            let result = sink.start(name.as_ref(), &attrs);
            self.sink_call(result);
        }
        if depth == 1 && name.as_ref() == b"resources" {
            self.resources_depth = Some(depth);
        }
        self.stack.push(Frame {
            keep,
            name: name.as_ref().to_vec(),
        });
        Ok(())
    }

    fn empty(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        sink: &mut dyn XmlSink,
    ) -> Result<(), String> {
        self.flush(false, sink)?;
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
            let result = sink.empty(name.as_ref(), &attrs);
            self.sink_call(result);
        }
        Ok(())
    }

    fn end(
        &mut self,
        element: &quick_xml::events::BytesEnd<'_>,
        sink: &mut dyn XmlSink,
    ) -> Result<(), String> {
        self.flush(true, sink)?;
        let frame = self.stack.pop().ok_or("unmatched closing element")?;
        let depth = self.stack.len();
        if self.resources_depth == Some(depth) {
            self.resources_depth = None;
        }
        if frame.keep {
            let result = sink.end(element.name().as_ref());
            self.sink_call(result);
        }
        if depth == 0 {
            self.root_closed = true;
        }
        Ok(())
    }

    fn text(&mut self, bytes: &[u8]) -> Result<(), String> {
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

    fn cdata(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            return Err("CDATA outside root element".to_owned());
        }
        self.pending.extend_from_slice(bytes);
        Ok(())
    }

    fn reference(&mut self, name: &[u8]) -> Result<(), String> {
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

    fn doctype(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.root_seen || self.doctype_seen {
            return Err("misplaced DOCTYPE".to_owned());
        }
        self.doctype_seen = true;
        parse_doctype(bytes, &mut self.entities)
    }

    fn flush(&mut self, next_is_end: bool, sink: &mut dyn XmlSink) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let bytes = std::mem::take(&mut self.pending);
        let whitespace = bytes
            .iter()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
        if self.stack.is_empty() && !whitespace && (!self.root_seen || self.root_closed) {
            return Err("text outside root element".to_owned());
        }
        let generated = if whitespace
            && next_is_end
            && self.role == XmlRole::Model
            && self
                .stack
                .last()
                .is_some_and(|frame| frame.name == b"metadata")
        {
            let mut generated = WHITESPACE_MARKER.as_bytes().to_vec();
            for byte in bytes {
                let reference = match byte {
                    b' ' => b"&#xE001;".as_slice(),
                    b'\t' => b"&#xE002;".as_slice(),
                    b'\n' => b"&#xE003;".as_slice(),
                    b'\r' => b"&#xE004;".as_slice(),
                    _ => unreachable!("pending text is whitespace only"),
                };
                generated.extend_from_slice(reference);
            }
            generated
        } else {
            let mut escaped = Vec::with_capacity(bytes.len());
            escape_text(&mut escaped, &bytes);
            escaped
        };
        let result = sink.text(&generated);
        self.sink_call(result);
        Ok(())
    }

    fn finish(&mut self, sink: &mut dyn XmlSink) -> Result<(), String> {
        self.flush(false, sink)?;
        if !self.root_seen || !self.root_closed || !self.stack.is_empty() {
            return Err("missing or unclosed root element".to_owned());
        }
        Ok(())
    }
}

pub(crate) fn stream_model(
    reader: &mut dyn Read,
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
    size_hint: u64,
    sink: &mut dyn XmlSink,
) -> Result<(), StreamError> {
    let decoder = super::decoder::open(reader).map_err(StreamError::Xml)?;
    let buffered = BufReader::new(decoder);
    let mut xml_reader = Reader::from_reader(buffered);
    xml_reader.config_mut().allow_dangling_amp = false;
    xml_reader.config_mut().check_comments = true;
    xml_reader.config_mut().check_end_names = true;
    let mut normalizer = StreamNormalizer::new(role, backup_ids, size_hint as usize);
    let mut buf = Vec::new();
    loop {
        let event = match xml_reader.read_event_into(&mut buf) {
            Ok(event) => event,
            Err(error) => {
                let buffered = xml_reader.into_inner();
                let decoder = buffered.into_inner();
                if let Some(decode_error) = decoder.error() {
                    return Err(StreamError::Xml(decode_error));
                }
                return Err(StreamError::Xml(error.to_string()));
            }
        };
        let handled = match event {
            Event::Start(element) => normalizer.start(&element, sink),
            Event::Empty(element) => normalizer.empty(&element, sink),
            Event::End(element) => normalizer.end(&element, sink),
            Event::Text(value) => normalizer.text(value.as_ref()),
            Event::CData(value) => normalizer.cdata(value.as_ref()),
            Event::GeneralRef(value) => normalizer.reference(value.as_ref()),
            Event::Comment(_) | Event::PI(_) => Ok(()),
            Event::DocType(value) => normalizer
                .flush(false, sink)
                .and_then(|()| normalizer.doctype(value.as_ref())),
            Event::Decl(_) => Err("misplaced XML declaration".to_owned()),
            Event::Eof => break,
        };
        handled.map_err(StreamError::Xml)?;
        buf.clear();
    }
    normalizer.finish(sink).map_err(StreamError::Xml)?;
    if let Some(error) = normalizer.sink_error {
        return Err(StreamError::Sink(error));
    }
    Ok(())
}
