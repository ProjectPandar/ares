//! Streams `<vertices>`/`<triangles>` into `Mesh` buffers and writes a skeleton
//! with their content removed for the present serde reader.

use super::super::official_attributes::{attribute_float, attribute_int};
use super::{Mesh, Triangle, Vertex};
use quick_xml::{Reader, events::Event};

pub(crate) struct Extracted {
    pub(crate) skeleton: Vec<u8>,
    pub(crate) meshes: Vec<Mesh>,
}

fn local(name: &[u8]) -> &[u8] {
    name.rsplit(|byte| *byte == b':').next().unwrap_or(name)
}

fn parse_vertex(start: &quick_xml::events::BytesStart<'_>) -> Option<Vertex> {
    let mut vertex = Vertex {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    for attribute in start.attributes() {
        let attribute = attribute.ok()?;
        let key = local(attribute.key.as_ref());
        let value = attribute.unescape_value().ok()?;
        match key {
            b"x" => vertex.x = attribute_float(Some(&value)),
            b"y" => vertex.y = attribute_float(Some(&value)),
            b"z" => vertex.z = attribute_float(Some(&value)),
            _ => {}
        }
    }
    Some(vertex)
}

fn parse_triangle(start: &quick_xml::events::BytesStart<'_>) -> Option<Triangle> {
    let mut triangle = Triangle {
        v1: 0,
        v2: 0,
        v3: 0,
        paint_supports: Default::default(),
        paint_color: Default::default(),
        paint_fuzzy_skin: Default::default(),
        paint_seam: Default::default(),
        face_property: Box::from(""),
    };
    for attribute in start.attributes() {
        let attribute = attribute.ok()?;
        let key = local(attribute.key.as_ref());
        let value = attribute.unescape_value().ok()?;
        match key {
            b"v1" => triangle.v1 = attribute_int(Some(&value)) as u32,
            b"v2" => triangle.v2 = attribute_int(Some(&value)) as u32,
            b"v3" => triangle.v3 = attribute_int(Some(&value)) as u32,
            b"paint_supports" => {
                triangle.paint_supports =
                    super::super::facets_annotation::TriangleCodes::parse(&value).ok()?
            }
            b"paint_color" => {
                triangle.paint_color =
                    super::super::facets_annotation::TriangleCodes::parse(&value).ok()?
            }
            b"paint_fuzzy_skin" => {
                triangle.paint_fuzzy_skin =
                    super::super::facets_annotation::TriangleCodes::parse(&value).ok()?
            }
            b"paint_seam" => {
                triangle.paint_seam =
                    super::super::facets_annotation::TriangleCodes::parse(&value).ok()?
            }
            b"face_property" => triangle.face_property = Box::from(value.as_ref()),
            _ => {}
        }
    }
    Some(triangle)
}

pub(crate) fn extract(input: &[u8]) -> Option<Extracted> {
    let mut reader = Reader::from_reader(input);
    reader.config_mut().enable_all_checks(true);
    let mut buffer = Vec::new();
    let mut skeleton = Vec::new();
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let mut meshes: Vec<Mesh> = Vec::new();
    let mut current_mesh: Option<Mesh> = None;
    let mut mesh_active = false;
    let mut container: Option<u8> = None;
    let mut previous_end = 0usize;
    loop {
        let event = reader.read_event_into(&mut buffer).ok()?;
        let end = reader.buffer_position() as usize;
        let raw = input.get(previous_end..end).unwrap_or(&[]);
        previous_end = end;
        match event {
            Event::Eof => break,
            Event::Start(start) => {
                let name = local(start.name().as_ref()).to_vec();
                if let Some(kind) = container {
                    match (kind, name.as_slice()) {
                        (1, b"vertex") => current_mesh
                            .as_mut()?
                            .vertices
                            .vertices
                            .push(parse_vertex(&start)?),
                        (2, b"triangle") => current_mesh
                            .as_mut()?
                            .triangles
                            .triangles
                            .push(parse_triangle(&start)?),
                        _ => return None,
                    }
                    stack.push(name);
                    continue;
                }
                skeleton.extend_from_slice(raw);
                if name.as_slice() == b"mesh"
                    && stack.len() >= 2
                    && stack[stack.len() - 1] == b"object"
                    && stack[stack.len() - 2] == b"resources"
                {
                    mesh_active = true;
                    current_mesh = Some(Mesh::default());
                } else if (name.as_slice() == b"vertices" || name.as_slice() == b"triangles")
                    && mesh_active
                    && stack.last().is_some_and(|last| last.as_slice() == b"mesh")
                {
                    container = Some(if name.as_slice() == b"vertices" { 1 } else { 2 });
                }
                stack.push(name);
            }
            Event::Empty(start) => {
                let qname = start.name();
                let name = local(qname.as_ref());
                if let Some(kind) = container {
                    match (kind, name) {
                        (1, b"vertex") => current_mesh
                            .as_mut()?
                            .vertices
                            .vertices
                            .push(parse_vertex(&start)?),
                        (2, b"triangle") => current_mesh
                            .as_mut()?
                            .triangles
                            .triangles
                            .push(parse_triangle(&start)?),
                        _ => return None,
                    }
                    continue;
                }
                skeleton.extend_from_slice(raw);
                if name == b"mesh"
                    && stack.len() >= 2
                    && stack[stack.len() - 1] == b"object"
                    && stack[stack.len() - 2] == b"resources"
                {
                    meshes.push(Mesh::default());
                }
            }
            Event::End(end_event) => {
                let qname = end_event.name();
                let name = local(qname.as_ref());
                if let Some(kind) = container {
                    if (kind == 1 && name == b"vertices") || (kind == 2 && name == b"triangles") {
                        skeleton.extend_from_slice(raw);
                        container = None;
                        stack.pop();
                    } else {
                        if stack.last().is_some_and(|last| last.as_slice() == name) {
                            stack.pop();
                        }
                    }
                    continue;
                }
                skeleton.extend_from_slice(raw);
                if name == b"mesh"
                    && mesh_active
                    && stack.last().is_some_and(|last| last.as_slice() == b"mesh")
                {
                    if let Some(mesh) = current_mesh.take() {
                        meshes.push(mesh);
                    }
                    mesh_active = false;
                }
                if stack.last().is_some_and(|last| last.as_slice() == name) {
                    stack.pop();
                }
            }
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {
                if container.is_some() {
                    if raw.iter().any(|byte| !byte.is_ascii_whitespace()) {
                        return None;
                    }
                } else {
                    skeleton.extend_from_slice(raw);
                }
            }
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {
                if container.is_none() {
                    skeleton.extend_from_slice(raw);
                }
            }
        }
    }
    if container.is_some() || mesh_active || current_mesh.is_some() || !stack.is_empty() {
        return None;
    }
    Some(Extracted { skeleton, meshes })
}
