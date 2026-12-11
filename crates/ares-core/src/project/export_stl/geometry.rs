use std::collections::HashMap;

use quick_xml::{Reader, events::Event};

use super::super::{
    ArchiveLimits, PackagePath, Point3d, ProjectArchive, StlUnit, Transform3d,
    model_xml::{ModelDocument, ModelObjectType, ModelUnit},
    relationships::{MODEL_RELATIONSHIP_TYPE, Relationships},
};
use super::{
    Face, SliceError, Vertex, coordinate_key, cross, dot, invalid, leaf_name, minus, normalized,
    unsupported,
};

const MODEL: &str = "3D/3dmodel.model";

pub(super) struct Mesh {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub faces: Vec<Face>,
    center: [f64; 3],
    offset: [f64; 3],
    unit_converted: bool,
}

impl Mesh {
    fn imported(
        name: String,
        mut vertices: Vec<Vertex>,
        faces: Vec<Face>,
        mut offset: [f64; 3],
    ) -> Result<Self, SliceError> {
        let (Some(&first), false) = (vertices.first(), faces.is_empty()) else {
            return Err(invalid("empty STL export mesh"));
        };
        let (min, max) = vertices.iter().fold((first, first), |(min, max), p| {
            (
                std::array::from_fn(|i| min[i].min(p[i])),
                std::array::from_fn(|i| max[i].max(p[i])),
            )
        });
        // ModelVolume::center_geometry_after_creation; then ModelObject::ensure_on_bed
        // (standalone import, before explicit repair). Its bounds are in double precision.
        let center = std::array::from_fn(|i| 0.5 * (f64::from(min[i]) + f64::from(max[i])));
        if center != [0.0; 3] {
            for point in &mut vertices {
                *point = std::array::from_fn(|i| point[i] + -(center[i] as f32));
            }
        }
        let min_z = vertices.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min);
        offset[2] += -(f64::from(min_z) + (center[2] + offset[2]));
        Ok(Self {
            name,
            vertices,
            faces,
            center,
            offset,
            unit_converted: false,
        })
    }

    pub(super) fn placed_vertices(&self) -> Result<Vec<Vertex>, SliceError> {
        self.vertices.iter().map(|p| self.place_vertex(p)).collect()
    }

    /// Vertices under an arranged instance matrix. Mirrors upstream
    /// `ModelInstance::transform_mesh` (`Model.cpp:3184`): one path for
    /// every matrix, acting on the raw (center-restored) vertices in
    /// double precision with a binary32 round-trip per transform, as
    /// `its_transform` does.
    pub(super) fn arranged_vertices(&self, matrix: [f64; 16]) -> Vec<Vertex> {
        self.vertices
            .iter()
            .map(|point| {
                let raw: [f64; 3] = std::array::from_fn(|i| {
                    f64::from((f64::from(point[i]) + self.center[i]) as f32)
                });
                apply_column_major(&raw, &matrix)
            })
            .collect()
    }

    /// Vertices under an oriented volume transform followed by an arranged
    /// instance matrix (`ModelObject::rotate` then instance placement):
    /// `its_transform` round-trips through binary32 per transform, so the
    /// volume application casts before the instance matrix applies.
    pub(super) fn oriented_vertices(&self, instance: [f64; 16], volume: [f64; 16]) -> Vec<Vertex> {
        self.vertices
            .iter()
            .map(|point| {
                let centered: [f64; 3] = std::array::from_fn(|i| f64::from(point[i]));
                let oriented = apply_column_major(&centered, &volume);
                let oriented: [f64; 3] = std::array::from_fn(|i| f64::from(oriented[i]));
                apply_column_major(&oriented, &instance)
            })
            .collect()
    }

    fn place_vertex(&self, p: &Vertex) -> Result<Vertex, SliceError> {
        let mut out = [0.0; 3];
        for (i, component) in out.iter_mut().enumerate() {
            let restored = f64::from(p[i]) + self.center[i];
            let raw = restored as f32;
            // Unit conversion uses Native's two binary32 rounds (Model.cpp:1675–1703).
            // Keep the existing exact-restoration restriction for unconverted meshes.
            if !self.unit_converted && self.offset[i] != 0.0 && f64::from(raw) != restored {
                return Err(unsupported(
                    "STL export placement requires exact volume restoration",
                ));
            }
            *component = (f64::from(raw) + self.offset[i]) as f32;
        }
        Ok(out)
    }
}

fn apply_column_major(point: &[f64; 3], matrix: &[f64; 16]) -> Vertex {
    std::array::from_fn(|row| {
        (point[0] * matrix[row]
            + point[1] * matrix[4 + row]
            + point[2] * matrix[8 + row]
            + matrix[12 + row]) as f32
    })
}

pub(super) fn load(
    input: &[u8],
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Vec<Mesh>, SliceError> {
    let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("stl")) {
        return stl(input, filename, unit).map(|mesh| vec![mesh]);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf")) {
        return plain(input, unit);
    }
    Err(unsupported(if unit.is_some() {
        "STL unit conversion requires STL or plain 3MF input"
    } else {
        "STL export expects STL or plain 3MF input"
    }))
}

pub(super) fn solid_volumes(input: &[u8], filename: &str) -> Result<Vec<f32>, SliceError> {
    let is_3mf = filename
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("3mf"));
    if is_3mf {
        let meshes = plain(input, None)?;
        return Ok(meshes
            .iter()
            .map(|mesh| its_volume(&mesh.vertices, &mesh.faces))
            .collect());
    }
    Ok(vec![crate::stl::load_closed(input)?.1])
}

pub(super) fn load_closed_model(input: &[u8]) -> Result<(crate::Model, f32), SliceError> {
    crate::stl::load_closed(input)
}

/// Placement model for one plain mesh, built from its restored raw
/// vertices so the arranged route scores the same centered volume
/// an STL import of the same geometry would produce
/// (`ModelObject::add_volume` centers every volume alike).
pub(super) fn arranged_model(mesh: &Mesh) -> crate::ImportedStl {
    let triangles = mesh
        .faces
        .iter()
        .map(|face| {
            crate::Triangle::new((*face).map(|index| {
                let vertex = mesh.vertices[index];
                crate::Point3::new(
                    (f64::from(vertex[0]) + mesh.center[0]) as f32,
                    (f64::from(vertex[1]) + mesh.center[1]) as f32,
                    (f64::from(vertex[2]) + mesh.center[2]) as f32,
                )
            }))
        })
        .collect();
    let model = crate::Model::new(crate::InputFormat::ThreeMf, triangles);
    crate::ImportedStl::from_model(&model, its_volume(&mesh.vertices, &mesh.faces), &mesh.name)
}

/// Orientation model for one plain mesh, with the plain
/// decomposition (`bbs_3mf.cpp:2337-2358`): the model is built from
/// the already-centered vertices, so `from_model` re-centers it to
/// a ≈zero volume offset, and the instance carries the world
/// offset (bbox center plus build-item offset) instead of the
/// STL grounding default.
pub(super) fn orientation_model(mesh: &Mesh) -> crate::ImportedStl {
    let triangles = mesh
        .faces
        .iter()
        .map(|face| {
            crate::Triangle::new((*face).map(|index| {
                let vertex = mesh.vertices[index];
                crate::Point3::new(vertex[0], vertex[1], vertex[2])
            }))
        })
        .collect();
    let model = crate::Model::new(crate::InputFormat::ThreeMf, triangles);
    let offset: [f64; 3] = std::array::from_fn(|i| mesh.center[i] + mesh.offset[i]);
    crate::ImportedStl::from_model(&model, its_volume(&mesh.vertices, &mesh.faces), &mesh.name)
        .with_plain_instance_offset(Point3d::new(offset[0], offset[1], offset[2]))
}

fn stl(input: &[u8], filename: &str, unit: Option<StlUnit>) -> Result<Mesh, SliceError> {
    let (model, _solid_volume) = load_closed_model(input)?;
    mesh_from_model(&model, filename, unit)
}

pub(super) fn mesh_from_model(
    model: &crate::Model,
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Mesh, SliceError> {
    let mut index = HashMap::new();
    let mut vertices = Vec::new();
    let faces = model
        .triangles()
        .iter()
        .map(|triangle| {
            triangle.vertices().map(|p| {
                let point = [p.x, p.y, p.z];
                *index.entry(coordinate_key(point)).or_insert_with(|| {
                    vertices.push(point);
                    vertices.len() - 1
                })
            })
        })
        .collect();
    let mut mesh = Mesh::imported(filename.to_owned(), vertices, faces, [0.0; 3])?;
    if let Some(unit) = unit {
        let scale = unit.millimeter_scale();
        for point in &mut mesh.vertices {
            *point = point.map(|value| value * scale);
        }
        // ModelObject::scale_mesh_after_creation scales volume offsets, not instance offsets.
        mesh.center = mesh.center.map(|value| value * f64::from(scale));
        mesh.unit_converted = true;
    }
    Ok(mesh)
}

fn plain(input: &[u8], unit: Option<StlUnit>) -> Result<Vec<Mesh>, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    if archive
        .paths()
        .any(|path| !matches!(path.as_str(), MODEL | "_rels/.rels" | "[Content_Types].xml"))
    {
        return Err(unsupported(
            "STL export does not accept project or auxiliary archive members",
        ));
    }
    let relationships = archive.read(&PackagePath::entry(b"_rels/.rels")?)?;
    let relationships: Relationships = quick_xml::de::from_reader(relationships.as_slice())
        .map_err(|err| invalid(err.to_string()))?;
    if relationships.relationships.len() != 1
        || relationships
            .resolve_required(&PackagePath::root(), MODEL_RELATIONSHIP_TYPE)?
            .as_str()
            != MODEL
    {
        return Err(unsupported(
            "STL export requires one root 3MF model relationship",
        ));
    }
    let bytes = archive.read(&PackagePath::entry(MODEL.as_bytes())?)?;
    check_plain_xml(&bytes)?;
    let doc: ModelDocument =
        quick_xml::de::from_reader(bytes.as_slice()).map_err(|err| invalid(err.to_string()))?;
    doc.validate()?;
    if doc.unit != ModelUnit::Millimeter || doc.build.items.is_empty() {
        return Err(unsupported(
            "STL export requires a nonempty millimetre 3MF build",
        ));
    }
    let count = doc.resources.objects.len();
    let mut objects = doc
        .resources
        .objects
        .into_iter()
        .map(|object| (object.id, object))
        .collect::<HashMap<_, _>>();
    if objects.len() != count || doc.build.items.len() != count {
        return Err(unsupported(
            "STL export requires one build item per model object",
        ));
    }
    doc.build.items.into_iter().enumerate().map(|(position, item)| {
        let Some(object) = objects.remove(&item.object_id) else {
            return Err(unsupported("STL export requires one build item per model object"));
        };
        if !item.printable || !item.auto_drop || item.transform.without_translation() != Transform3d::default() || object.object_type != ModelObjectType::Model {
            return Err(unsupported("STL export requires a printable mesh with translation only and automatic bed placement"));
        }
        // bbs_3mf.cpp:2298-2304: the assemble loop overwrites every
        // metadata-free object's name with its `name` attribute, or
        // `Object_<index + 1>` when empty. The parse-time stem rename
        // at :3758-3763 never survives assembly.
        let name = if object.name.is_empty() {
            format!("Object_{}", position + 1)
        } else {
            object.name
        };
        if !leaf_name(&name) {
            return Err(unsupported("STL export requires safe named 3MF objects"));
        }
        let Some(geometry) = object.mesh else {
            return Err(unsupported("STL export requires a mesh, not components"));
        };
        let vertices = geometry.vertices.vertices.into_iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>();
        let mut faces = geometry.triangles.triangles.into_iter().map(|f| [f.v1 as usize, f.v2 as usize, f.v3 as usize]).collect::<Vec<_>>();
        orient_imported_mesh(&vertices, &mut faces);
        let m = item.transform.to_column_major();
        let mut mesh = Mesh::imported(name, vertices, faces, [m[12], m[13], m[14]])?;
        if let Some(unit) = unit
            && unit.scales_volume(its_volume(&mesh.vertices, &mesh.faces))
        {
            // convert_from_meters/imperial (Model.cpp:1003-1013/:1030-1041)
            // scale only sub-threshold objects. scale_mesh_after_creation
            // (Model.cpp:1991-1998) scales the geometry; a plain volume
            // carries no offset at center scale, so its center stays
            // unscaled (measured Native).
            let scale = unit.millimeter_scale();
            for point in &mut mesh.vertices {
                *point = point.map(|value| value * scale);
            }
            mesh.unit_converted = true;
        }
        Ok(mesh)
    }).collect()
}

// bbs_3mf.cpp:5343, TriangleMesh.cpp:1479 (native volume test before centering).
fn orient_imported_mesh(vertices: &[Vertex], faces: &mut [Face]) {
    if its_volume(vertices, faces) < 0.0 {
        for face in faces {
            face.swap(1, 2);
        }
    }
}

// TriangleMesh.cpp:1479-1495 its_volume, as read by TriangleMesh::volume
// (:249) for the Model.cpp:978/:1018 unit thresholds.
fn its_volume(vertices: &[Vertex], faces: &[Face]) -> f32 {
    let Some(&origin) = vertices.first() else {
        return 0.0;
    };
    faces.iter().fold(0.0, |sum, &face| {
        let [a, b, c] = face.map(|i| vertices[i]);
        let v = cross(minus(b, a), minus(c, a));
        let area = 0.5 * dot(v, v).sqrt();
        sum + area * dot(normalized(v), minus(a, origin)) / 3.0
    })
}

// Do not silently drop attributes or resources unknown to the shared 3MF reader.
fn check_plain_xml(bytes: &[u8]) -> Result<(), SliceError> {
    let mut reader = Reader::from_reader(bytes);
    loop {
        let event = reader
            .read_event()
            .map_err(|err| invalid(err.to_string()))?;
        let node = match event {
            Event::Start(node) | Event::Empty(node) => node,
            Event::Eof => return Ok(()),
            Event::DocType(_) => {
                return Err(unsupported(
                    "STL export does not accept a 3MF document type",
                ));
            }
            _ => continue,
        };
        let tag = node.name();
        let keys: &[&[u8]] = match tag.as_ref() {
            b"model" => &[b"xmlns", b"unit", b"xml:lang"],
            b"object" => &[b"id", b"name", b"type"],
            b"item" => &[b"objectid", b"transform", b"printable", b"auto_drop"],
            b"vertex" => &[b"x", b"y", b"z"],
            b"triangle" => &[b"v1", b"v2", b"v3"],
            b"build" | b"resources" | b"mesh" | b"vertices" | b"triangles" => &[],
            _ => {
                return Err(unsupported(
                    "STL export does not support advanced 3MF elements",
                ));
            }
        };
        for attribute in node.attributes() {
            let attr = attribute.map_err(|err| invalid(err.to_string()))?;
            if !keys.contains(&attr.key.as_ref()) {
                return Err(unsupported(
                    "STL export does not support advanced 3MF attributes",
                ));
            }
        }
    }
}
