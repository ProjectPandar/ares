//! One-pass model XML sink: streams mesh vertices/triangles/annotations into compact arrays
//! and keeps only the non-mesh XML for the existing serde metadata model.

use std::io::Read;

use crate::SliceError;

use super::super::facets_annotation::{FacetsAnnotation, TriangleCodes};
use super::super::official_attributes::{attribute_float, attribute_int};
use super::super::xml::XmlRole;
use super::super::xml::expat::escape::escape_attribute;
use super::super::xml::expat::stream::{StreamError, XmlAttrs, XmlSink, stream_model};

#[derive(Clone, Default)]
pub(crate) struct PaintBuild {
    mapping: Vec<(usize, usize)>,
    codes: Vec<u8>,
}

impl PaintBuild {
    pub(crate) fn subset(&self, start: usize, len: usize) -> PaintBuild {
        let mut out = PaintBuild::default();
        for (entry, &(triangle, offset)) in self.mapping.iter().enumerate() {
            if triangle < start || triangle >= start + len {
                continue;
            }
            let end = self
                .mapping
                .get(entry + 1)
                .map_or(self.codes.len(), |entry| entry.1);
            out.push(triangle - start, &self.codes[offset..end]);
        }
        out
    }

    fn push(&mut self, triangle: usize, codes: &[u8]) {
        if codes.is_empty() {
            return;
        }
        self.mapping.push((triangle, self.codes.len()));
        self.codes.extend_from_slice(codes);
    }

    pub(crate) fn finish(self) -> FacetsAnnotation {
        FacetsAnnotation::from_mapping_codes(self.mapping, self.codes)
    }
}

#[derive(Clone, Default)]
pub(crate) struct StreamedMesh {
    pub(crate) vertices: Vec<[f32; 3]>,
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) face_properties: Vec<Box<str>>,
    pub(crate) supported: PaintBuild,
    pub(crate) mmu: PaintBuild,
    pub(crate) fuzzy: PaintBuild,
    pub(crate) seam: PaintBuild,
}

impl StreamedMesh {
    pub(crate) fn validate_vertices(&self, millimeter_factor: f32) -> Result<(), SliceError> {
        if self.vertices.is_empty() || self.triangles.is_empty() {
            return Ok(());
        }
        if self
            .vertices
            .iter()
            .flatten()
            .any(|component| !component.is_finite() || !(component * millimeter_factor).is_finite())
        {
            return Err(SliceError::InvalidInput(
                "project mesh vertices must be finite".to_owned(),
            ));
        }
        Ok(())
    }

    pub(crate) fn validate_indices(&self) -> Result<(), SliceError> {
        let vertex_count = self.vertices.len();
        if self
            .triangles
            .iter()
            .flatten()
            .any(|index| *index as usize >= vertex_count)
        {
            return Err(SliceError::model_read(SliceError::InvalidInput(
                "project mesh triangle references a missing vertex".to_owned(),
            )));
        }
        Ok(())
    }
}

fn write_tag(out: &mut Vec<u8>, name: &[u8], attrs: &XmlAttrs, empty: bool) {
    out.push(b'<');
    out.extend_from_slice(name);
    for (key, value) in attrs {
        out.push(b' ');
        out.extend_from_slice(key);
        out.extend_from_slice(b"=\"");
        escape_attribute(out, value);
        out.push(b'"');
    }
    out.extend_from_slice(if empty { b"/>" } else { b">" });
}

fn attr<'a>(attrs: &'a [(Vec<u8>, Vec<u8>)], name: &[u8]) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key.as_slice() == name)
        .map(|(_, value)| std::str::from_utf8(value).unwrap_or(""))
}

struct ModelSink {
    xml: Vec<u8>,
    meshes: Vec<Option<StreamedMesh>>,
    object_count: usize,
    current_object: Option<usize>,
    in_resources: bool,
    in_mesh: bool,
    mesh_level: usize,
    mesh_sequence: Option<MeshSequence>,
    sequence_child_seen: bool,
    sequence_pending_text: bool,
    mesh: Option<StreamedMesh>,
}

#[derive(Clone, Copy, PartialEq)]
enum MeshSequence {
    Vertices,
    Triangles,
}

impl ModelSink {
    fn new() -> Self {
        Self {
            xml: Vec::new(),
            meshes: Vec::new(),
            object_count: 0,
            current_object: None,
            in_resources: false,
            in_mesh: false,
            mesh_level: 0,
            mesh_sequence: None,
            sequence_child_seen: false,
            sequence_pending_text: false,
            mesh: None,
        }
    }

    fn attach_mesh(&mut self, mesh: StreamedMesh) {
        if let Some(index) = self.current_object {
            if self.meshes.len() <= index {
                self.meshes.resize_with(index + 1, || None);
            }
            self.meshes[index] = Some(mesh);
        }
    }

    fn record_vertex(&mut self, attrs: &XmlAttrs) {
        if let Some(mesh) = &mut self.mesh {
            mesh.vertices.push([
                attribute_float(attr(attrs, b"x")),
                attribute_float(attr(attrs, b"y")),
                attribute_float(attr(attrs, b"z")),
            ]);
        }
    }

    fn record_triangle(&mut self, attrs: &XmlAttrs) -> Result<(), String> {
        let Some(mesh) = &mut self.mesh else {
            return Ok(());
        };
        let index = mesh.triangles.len();
        let v1 = attribute_int(attr(attrs, b"v1")) as u32;
        let v2 = attribute_int(attr(attrs, b"v2")) as u32;
        let v3 = attribute_int(attr(attrs, b"v3")) as u32;
        let parse = |key: &[u8]| -> Result<Option<TriangleCodes<32>>, String> {
            let Some(text) = attr(attrs, key) else {
                return Ok(None);
            };
            if text.is_empty() {
                return Ok(None);
            }
            TriangleCodes::<32>::from_wire(text)
                .map(Some)
                .map_err(str::to_owned)
        };
        let supported = parse(b"paint_supports")?;
        let color = parse(b"paint_color")?;
        let fuzzy = parse(b"paint_fuzzy_skin")?;
        let seam = parse(b"paint_seam")?;
        mesh.triangles.push([v1, v2, v3]);
        mesh.face_properties
            .push(attr(attrs, b"face_property").unwrap_or_default().into());
        if let Some(codes) = supported {
            mesh.supported.push(index, codes.as_slice());
        }
        if let Some(codes) = color {
            mesh.mmu.push(index, codes.as_slice());
        }
        if let Some(codes) = fuzzy {
            mesh.fuzzy.push(index, codes.as_slice());
        }
        if let Some(codes) = seam {
            mesh.seam.push(index, codes.as_slice());
        }
        Ok(())
    }

    fn check_mesh_child(&mut self, sequence: MeshSequence) -> Result<(), String> {
        if self.mesh_sequence == Some(sequence) {
            if self.sequence_child_seen && self.sequence_pending_text {
                return Err("unexpected text between mesh elements".to_owned());
            }
            self.sequence_child_seen = true;
            self.sequence_pending_text = false;
        }
        Ok(())
    }

    fn mesh_start(&mut self, name: &[u8], attrs: &XmlAttrs) -> Result<(), String> {
        self.mesh_level += 1;
        match name {
            b"vertices" => {
                self.mesh_sequence = Some(MeshSequence::Vertices);
                self.sequence_child_seen = false;
                self.sequence_pending_text = false;
            }
            b"triangles" => {
                self.mesh_sequence = Some(MeshSequence::Triangles);
                self.sequence_child_seen = false;
                self.sequence_pending_text = false;
            }
            b"vertex" => {
                self.check_mesh_child(MeshSequence::Vertices)?;
                self.record_vertex(attrs);
            }
            b"triangle" => {
                self.check_mesh_child(MeshSequence::Triangles)?;
                self.record_triangle(attrs)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn mesh_empty(&mut self, name: &[u8], attrs: &XmlAttrs) -> Result<(), String> {
        match name {
            b"mesh" => self.attach_mesh(StreamedMesh::default()),
            b"vertex" => {
                self.check_mesh_child(MeshSequence::Vertices)?;
                self.record_vertex(attrs);
            }
            b"triangle" => {
                self.check_mesh_child(MeshSequence::Triangles)?;
                self.record_triangle(attrs)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn mesh_end(&mut self, name: &[u8]) {
        if name == b"vertices" || name == b"triangles" {
            self.mesh_sequence = None;
            self.sequence_child_seen = false;
            self.sequence_pending_text = false;
        }
        self.mesh_level = self.mesh_level.saturating_sub(1);
    }
}

impl ModelSink {
    fn end_mesh(&mut self, name: &[u8]) {
        if name != b"mesh" {
            self.mesh_end(name);
            return;
        }
        self.in_mesh = false;
        self.mesh_level = 0;
        self.mesh_sequence = None;
        self.sequence_child_seen = false;
        self.sequence_pending_text = false;
        if let Some(mesh) = self.mesh.take() {
            self.attach_mesh(mesh);
        }
    }
}

impl XmlSink for ModelSink {
    fn start(&mut self, name: &[u8], attrs: &XmlAttrs) -> Result<(), String> {
        if self.in_mesh {
            return self.mesh_start(name, attrs);
        }
        match name {
            b"mesh" => {
                self.in_mesh = true;
                self.mesh_level = 0;
                self.mesh_sequence = None;
                self.sequence_child_seen = false;
                self.sequence_pending_text = false;
                self.mesh = Some(StreamedMesh::default());
                return Ok(());
            }
            b"resources" => self.in_resources = true,
            b"object" if self.in_resources => {
                self.current_object = Some(self.object_count);
                self.meshes.push(None);
                self.object_count += 1;
            }
            _ => {}
        }
        write_tag(&mut self.xml, name, attrs, false);
        Ok(())
    }

    fn empty(&mut self, name: &[u8], attrs: &XmlAttrs) -> Result<(), String> {
        if self.in_mesh {
            return self.mesh_empty(name, attrs);
        }
        if name == b"object" && self.in_resources {
            self.meshes.push(None);
            self.object_count += 1;
        }
        write_tag(&mut self.xml, name, attrs, true);
        Ok(())
    }

    fn end(&mut self, name: &[u8]) -> Result<(), String> {
        if self.in_mesh {
            self.end_mesh(name);
            return Ok(());
        }
        if name == b"resources" {
            self.in_resources = false;
        }
        self.xml.extend_from_slice(b"</");
        self.xml.extend_from_slice(name);
        self.xml.push(b'>');
        if name == b"object" && self.in_resources {
            self.current_object = None;
        }
        Ok(())
    }

    fn text(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.in_mesh {
            if self.mesh_sequence.is_some()
                && self.mesh_level == 1
                && self.sequence_child_seen
                && !bytes
                    .iter()
                    .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
            {
                self.sequence_pending_text = true;
            }
        } else {
            self.xml.extend_from_slice(bytes);
        }
        Ok(())
    }
}

pub(crate) fn stream_model_document(
    reader: &mut dyn Read,
    role: XmlRole,
    backup_ids: Option<&mut std::collections::BTreeMap<u32, i32>>,
    size_hint: u64,
) -> Result<(Vec<u8>, Vec<Option<StreamedMesh>>), StreamError> {
    let mut sink = ModelSink::new();
    stream_model(reader, role, backup_ids, size_hint, &mut sink)?;
    Ok((sink.xml, sink.meshes))
}
