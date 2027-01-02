use crate::project::facets_annotation::TriangleCodes;
use crate::project::model_xml::{Mesh, Vertex};
use crate::project::official_attributes::{attribute_float, attribute_int};

pub(super) enum Element {
    Vertex(Vertex),
    Triangle {
        indices: [u32; 3],
        paint_supports: Option<TriangleCodes>,
        paint_color: Option<TriangleCodes>,
        paint_fuzzy_skin: Option<TriangleCodes>,
        paint_seam: Option<TriangleCodes>,
        face_property: Option<Box<str>>,
        unread_paint: bool,
    },
}

impl Element {
    pub(super) fn vertex() -> Self {
        Self::Vertex(Vertex {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        })
    }

    pub(super) fn triangle() -> Self {
        Self::Triangle {
            indices: [0; 3],
            paint_supports: None,
            paint_color: None,
            paint_fuzzy_skin: None,
            paint_seam: None,
            face_property: None,
            unread_paint: false,
        }
    }

    pub(super) fn attribute(&mut self, name: &[u8], value: &str) -> Result<(), String> {
        match self {
            Self::Vertex(vertex) => match name {
                b"x" => vertex.x = attribute_float(Some(value)),
                b"y" => vertex.y = attribute_float(Some(value)),
                b"z" => vertex.z = attribute_float(Some(value)),
                _ => {}
            },
            Self::Triangle {
                indices,
                paint_supports,
                paint_color,
                paint_fuzzy_skin,
                paint_seam,
                face_property,
                unread_paint,
            } => match name {
                b"v1" => indices[0] = attribute_int(Some(value)) as u32,
                b"v2" => indices[1] = attribute_int(Some(value)) as u32,
                b"v3" => indices[2] = attribute_int(Some(value)) as u32,
                b"paint_supports" => *paint_supports = Some(TriangleCodes::parse(value)?),
                b"paint_color" => *paint_color = Some(TriangleCodes::parse(value)?),
                b"paint_fuzzy_skin" => *paint_fuzzy_skin = Some(TriangleCodes::parse(value)?),
                b"paint_seam" => *paint_seam = Some(TriangleCodes::parse(value)?),
                b"face_property" => *face_property = Some(Box::from(value)),
                _ => *unread_paint |= name.starts_with(b"paint_") && !value.is_empty(),
            },
        }
        Ok(())
    }

    pub(super) fn finish(self, mesh: &mut Mesh) {
        match self {
            Self::Vertex(vertex) => mesh.vertices.vertices.push(vertex),
            Self::Triangle {
                indices,
                paint_supports,
                paint_color,
                paint_fuzzy_skin,
                paint_seam,
                face_property,
                unread_paint,
            } => {
                let index = mesh.triangles.triangles.len() as u32;
                mesh.triangles.triangles.push(indices);
                if let Some(codes) = paint_supports {
                    mesh.paint_supports.push((index, codes));
                }
                if let Some(codes) = paint_color {
                    mesh.paint_color.push((index, codes));
                }
                if let Some(codes) = paint_fuzzy_skin {
                    mesh.paint_fuzzy_skin.push((index, codes));
                }
                if let Some(codes) = paint_seam {
                    mesh.paint_seam.push((index, codes));
                }
                if let Some(property) = face_property {
                    mesh.face_properties.push((index, property));
                }
                mesh.unread_paint |= unread_paint;
            }
        }
    }
}
