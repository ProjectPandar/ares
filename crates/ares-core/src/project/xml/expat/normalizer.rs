use std::collections::BTreeMap;
use std::ops::Range;

use smallvec::SmallVec;

use super::mesh::Element;
use crate::project::model_xml::Mesh;

use super::super::{
    XmlRole, element,
    expat::entities::{Entities, expand_attribute, expand_text, parse_doctype},
    expat::escape::{escape_attribute, escape_text, mark_whitespace, write_tag},
    expat::output::Output,
    expat::validate::{Frame, validate_attribute_name, validate_name},
    model::ObjectBackup,
};

pub(super) struct Normalizer<'s, 'b> {
    role: XmlRole,
    backup_ids: Option<&'b mut BTreeMap<u32, i32>>,
    output: Output<'s>,
    stack: Vec<Frame>,
    pending: Vec<u8>,
    pending_range: Option<(usize, usize)>,
    root_seen: bool,
    root_closed: bool,
    entities: Entities,
    doctype_seen: bool,
    direct_bytes: usize,
    expanded_bytes: usize,
    mesh_depth: Option<usize>,
    current_mesh: Option<Mesh>,
    meshes: Vec<Mesh>,
}

impl<'s, 'b> Normalizer<'s, 'b> {
    pub(super) fn new(
        role: XmlRole,
        backup_ids: Option<&'b mut BTreeMap<u32, i32>>,
        direct_bytes: usize,
        source: &'s [u8],
    ) -> Self {
        Self {
            role,
            backup_ids,
            output: Output::new(source),
            stack: Vec::new(),
            pending: Vec::new(),
            pending_range: None,
            root_seen: false,
            root_closed: false,
            entities: Entities::default(),
            doctype_seen: false,
            direct_bytes,
            expanded_bytes: 0,
            mesh_depth: None,
            current_mesh: None,
            meshes: Vec::new(),
        }
    }

    pub(super) fn take_meshes(&mut self) -> Vec<Mesh> {
        std::mem::take(&mut self.meshes)
    }

    /// Whether the open elements below the root are `path`. Elements the handlers do not know are
    /// transparent, as their dispatch by name ignores them (`bbs_3mf.cpp:3556-3596`).
    fn inside(&self, path: &[&[u8]]) -> bool {
        self.stack
            .iter()
            .skip(1)
            .filter(|frame| frame.keep)
            .map(|frame| frame.name.as_slice())
            .eq(path.iter().copied())
    }

    /// The mesh element that starts with `name` here; its attributes go to the current mesh instead
    /// of the output.
    fn mesh_element(&self, name: &[u8]) -> Option<Element> {
        if self.role != XmlRole::Model {
            return None;
        }
        let (parent, element) = match name {
            b"vertex" => (b"vertices".as_slice(), Element::vertex()),
            b"triangle" => (b"triangles".as_slice(), Element::triangle()),
            _ => return None,
        };
        self.inside(&[b"resources", b"object", b"mesh", parent])
            .then_some(element)
    }

    pub(super) fn start(
        &mut self,
        range: Range<usize>,
        element: &quick_xml::events::BytesStart<'_>,
    ) -> Result<(), String> {
        self.element(range, element, false)
    }

    pub(super) fn empty(
        &mut self,
        range: Range<usize>,
        element: &quick_xml::events::BytesStart<'_>,
    ) -> Result<(), String> {
        self.element(range, element, true)
    }

    fn element(
        &mut self,
        range: Range<usize>,
        element: &quick_xml::events::BytesStart<'_>,
        empty: bool,
    ) -> Result<(), String> {
        let name = element.name();
        let depth = self.stack.len();
        if empty && depth == 0 {
            if self.root_seen || self.root_closed {
                return Err("multiple root elements".to_owned());
            }
            self.root_seen = true;
            self.root_closed = true;
        }
        if empty && depth > 0 && self.root_closed {
            return Err("content after root element".to_owned());
        }
        if !empty {
            self.open_depth(depth)?;
        }
        validate_name(name.as_ref())?;
        let mesh_element = self.mesh_element(name.as_ref());
        let keep =
            mesh_element.is_none() && (depth == 0 || element::allows(self.role, name.as_ref()));
        let attrs = self.attributes(element, name.as_ref(), mesh_element)?;
        if keep {
            let mut tag = Vec::new();
            write_tag(&mut tag, b'<', name.as_ref(), &attrs, empty);
            self.output.emit(range, &tag);
        } else {
            self.output.drop_range(range);
        }
        if self.role == XmlRole::Model
            && name.as_ref() == b"mesh"
            && self.inside(&[b"resources", b"object"])
        {
            if empty {
                self.meshes.push(Mesh::default());
            } else {
                self.mesh_depth = Some(depth);
                self.current_mesh = Some(Mesh::default());
            }
        }
        if !empty {
            self.stack.push(Frame {
                keep,
                name: name.as_ref().to_vec(),
            });
        }
        Ok(())
    }

    pub(super) fn end(
        &mut self,
        range: Range<usize>,
        element: &quick_xml::events::BytesEnd<'_>,
    ) -> Result<(), String> {
        let frame = self.stack.pop().ok_or("unmatched closing element")?;
        let depth = self.stack.len();
        if self.role == XmlRole::Model && self.mesh_depth == Some(depth) && frame.name == b"mesh" {
            if let Some(mesh) = self.current_mesh.take() {
                self.meshes.push(mesh);
            }
            self.mesh_depth = None;
        }
        if frame.keep {
            let mut tag = b"</".to_vec();
            tag.extend_from_slice(element.name().as_ref());
            tag.push(b'>');
            self.output.emit(range, &tag);
        } else {
            self.output.drop_range(range);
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

    pub(super) fn text(&mut self, range: Range<usize>, bytes: &[u8]) -> Result<(), String> {
        if bytes.windows(3).any(|window| window == b"]]>") {
            return Err("']]>' in character data".to_owned());
        }
        if self.role == XmlRole::Model
            && self.mesh_depth == Some(self.stack.len().saturating_sub(1))
            && self.stack.last().is_some_and(|frame| frame.name == b"mesh")
            && bytes
                .iter()
                .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            return Ok(());
        }
        let expanded = expand_text(
            bytes,
            &self.entities,
            &mut self.expanded_bytes,
            self.direct_bytes,
        )?;
        self.extend_pending(range, &expanded);
        Ok(())
    }

    pub(super) fn cdata(&mut self, range: Range<usize>, bytes: &[u8]) -> Result<(), String> {
        if self.stack.is_empty() {
            return Err("CDATA outside root element".to_owned());
        }
        self.extend_pending(range, bytes);
        Ok(())
    }

    pub(super) fn reference(&mut self, range: Range<usize>, name: &[u8]) -> Result<(), String> {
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
        self.extend_pending(range, &expanded);
        Ok(())
    }

    pub(super) fn ignored(&mut self, range: Range<usize>) {
        if let Some((_, end)) = &mut self.pending_range {
            *end = range.end;
        } else {
            self.output.drop_range(range);
        }
    }

    pub(super) fn doctype(&mut self, range: Range<usize>, bytes: &[u8]) -> Result<(), String> {
        if self.root_seen || self.doctype_seen {
            return Err("misplaced DOCTYPE".to_owned());
        }
        self.doctype_seen = true;
        parse_doctype(bytes, &mut self.entities)?;
        self.output.drop_range(range);
        Ok(())
    }

    fn extend_pending(&mut self, range: Range<usize>, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        match &mut self.pending_range {
            Some((_, end)) => *end = range.end,
            None => self.pending_range = Some((range.start, range.end)),
        }
    }

    pub(super) fn flush(&mut self, next_is_end: bool) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let bytes = std::mem::take(&mut self.pending);
        let range = self.pending_range.take().expect("pending text has a range");
        let range = range.0..range.1;
        let whitespace = bytes
            .iter()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
        if self.stack.is_empty() {
            if whitespace {
                self.output.emit(range, &bytes);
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
            self.output.emit(range, &mark_whitespace(&bytes));
            return Ok(());
        }
        let mut escaped = Vec::with_capacity(bytes.len());
        escape_text(&mut escaped, &bytes);
        self.output.emit(range, &escaped);
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<(std::borrow::Cow<'s, [u8]>, Vec<Mesh>), String> {
        if !self.root_seen
            || !self.root_closed
            || !self.stack.is_empty()
            || self.mesh_depth.is_some()
        {
            return Err("missing or unclosed root element".to_owned());
        }
        let meshes = self.take_meshes();
        Ok((self.output.finish(), meshes))
    }

    pub(super) fn into_output(self) -> Vec<u8> {
        self.output.finish_tolerant()
    }

    fn attributes(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        element_name: &[u8],
        mut mesh_element: Option<Element>,
    ) -> Result<Vec<u8>, String> {
        let capture =
            element_name == b"object" && self.backup_ids.is_some() && self.inside(&[b"resources"]);
        let mut object_backup = capture.then(ObjectBackup::default);
        let mut out = Vec::new();
        let mut seen: SmallVec<[&[u8]; 8]> = SmallVec::new();
        let mut attributes = element.attributes();
        attributes.with_checks(false);
        for attribute in attributes {
            let attribute = attribute.map_err(|error| error.to_string())?;
            let name = attribute.key.into_inner();
            validate_attribute_name(name)?;
            if seen.contains(&name) {
                return Err("duplicate attribute".to_owned());
            }
            seen.push(name);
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
            if let Some(element) = &mut mesh_element {
                element.attribute(name, &String::from_utf8_lossy(&value))?;
            } else if let Some(output_name) = self.attribute_name(element_name, name) {
                out.push(b' ');
                out.extend_from_slice(output_name);
                out.extend_from_slice(b"=\"");
                escape_attribute(&mut out, &value);
                out.push(b'"');
            }
        }
        if let Some(element) = mesh_element {
            let mesh = self.current_mesh.as_mut().expect("the mesh is open");
            element.finish(mesh);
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
}
