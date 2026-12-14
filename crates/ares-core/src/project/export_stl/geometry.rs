use std::collections::HashMap;

mod mesh;

use quick_xml::{Reader, events::Event};

use super::super::{
    ArchiveLimits, PackagePath, Point3d, ProjectArchive, ProjectVolumeType, StlUnit, Transform3d,
    model_xml::{ModelDocument, ModelObjectType, ModelUnit},
    relationships::{MODEL_RELATIONSHIP_TYPE, Relationships},
};
use super::{
    Face, SliceError, Vertex, coordinate_key, cross, dot, invalid, leaf_name, minus, normalized,
    unsupported,
};

const MODEL: &str = "3D/3dmodel.model";
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

pub(crate) use mesh::Mesh;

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
        if is_saved_project(input, filename) {
            return saved(input, unit);
        }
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
        if is_saved_project(input, filename) {
            return Err(unsupported(
                "saved STL export does not support unit conversion",
            ));
        }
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

/// Orientation model for one plain mesh, with the plain
/// decomposition (`bbs_3mf.cpp:2337-2358`): the model is built from
/// the already-centered vertices with a zero volume offset
/// (`from_plain_model` runs no second centering), and the instance
/// carries the world offset (bbox center plus build-item offset)
/// instead of the STL grounding default.
pub(super) fn orientation_model(mesh: &Mesh) -> crate::ImportedStl {
    let model = mesh_model(mesh, [0.0; 3]);
    let offset: [f64; 3] = std::array::from_fn(|i| mesh.center[i] + mesh.offset[i]);
    crate::ImportedStl::from_plain_model(
        &model,
        its_volume(&mesh.vertices, &mesh.faces),
        &mesh.name,
    )
    .with_plain_instance_offset(Point3d::new(offset[0], offset[1], offset[2]))
}

fn mesh_model(mesh: &Mesh, shift: [f64; 3]) -> crate::Model {
    let triangles = mesh
        .faces
        .iter()
        .map(|face| {
            crate::Triangle::new((*face).map(|index| {
                let vertex = mesh.vertices[index];
                let point: [f32; 3] =
                    std::array::from_fn(|axis| (f64::from(vertex[axis]) + shift[axis]) as f32);
                crate::Point3::new(point[0], point[1], point[2])
            }))
        })
        .collect();
    crate::Model::new(crate::InputFormat::ThreeMf, triangles)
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

pub(super) fn is_saved_project(input: &[u8], filename: &str) -> bool {
    if !filename
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("3mf"))
    {
        return false;
    }
    let Ok(archive) = ProjectArchive::open(input, ArchiveLimits::PROJECT) else {
        return false;
    };
    archive
        .paths()
        .any(|path| path.as_str().eq_ignore_ascii_case(MODEL_SETTINGS))
}

fn saved(input: &[u8], unit: Option<StlUnit>) -> Result<Vec<Mesh>, SliceError> {
    if unit.is_some() {
        return Err(unsupported(
            "saved STL export does not support unit conversion",
        ));
    }
    let project = crate::load_project(input)?;
    if project.plates().len() > 1 {
        return Err(unsupported("saved STL export requires at most one plate"));
    }
    if project.objects().is_empty() {
        return Err(unsupported("saved STL export requires at least one object"));
    }
    if project.unsupported_cut_information {
        return Err(unsupported(
            "saved STL export does not support cut information",
        ));
    }
    let mut meshes = Vec::with_capacity(project.objects().len());
    for object in project.objects() {
        let [volume] = object.volumes() else {
            return Err(unsupported(
                "saved STL export requires one volume per object",
            ));
        };
        if volume.volume_type() != ProjectVolumeType::ModelPart || volume.precise_seam().is_some() {
            return Err(unsupported("saved STL export requires a model part volume"));
        }
        let [instance] = object.instances() else {
            return Err(unsupported(
                "saved STL export requires one instance per object",
            ));
        };
        if instance.transform().without_translation() != Transform3d::IDENTITY
            || volume.transform().without_translation() != Transform3d::IDENTITY
        {
            return Err(unsupported(
                "saved STL export requires translation-only transforms",
            ));
        }
        if volume.cut_connector.is_some() {
            return Err(unsupported(
                "saved STL export does not support cut information",
            ));
        }
        let name = object.name().to_owned();
        if !leaf_name(&name) {
            return Err(unsupported("saved STL export requires a named object"));
        }
        let mesh_data = volume.mesh();
        let vertices: Vec<Vertex> = mesh_data
            .vertices()
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect();
        let faces: Vec<Face> = mesh_data
            .triangles()
            .iter()
            .map(|triangle| triangle.map(|index| index as usize))
            .collect();
        if vertices.is_empty() || faces.is_empty() {
            return Err(invalid("empty saved STL export mesh"));
        }
        let mut mesh = Mesh {
            name,
            vertices,
            faces,
            center: [0.0; 3],
            offset: [0.0; 3],
            unit_converted: false,
            from_plain_3mf: false,
            from_saved_project: true,
        };
        mesh.vertices = mesh.oriented_vertices(
            instance.transform().to_column_major(),
            volume.transform().to_column_major(),
        );
        meshes.push(mesh);
    }
    Ok(meshes)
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
        // The plain decomposition (`bbs_3mf.cpp:2337-2358`) is this
        // load's origin: centered geometry, zero volume offset, and
        // the world offset on the instance.
        mesh.from_plain_3mf = true;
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
