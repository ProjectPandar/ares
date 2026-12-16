use std::collections::{BTreeMap, HashMap};

mod mesh;
mod saved;

use super::super::{
    ArchiveLimits, PackagePath, ProjectArchive, StlUnit,
    model_xml::ModelDocument,
    relationships::{MODEL_RELATIONSHIP_TYPE, Relationships},
    xml::{XmlRole, deserialize_xml},
};
use super::{
    Face, SliceError, Vertex, coordinate_key, cross, dot, invalid, leaf_name, minus, normalized,
    unsupported,
};

pub(crate) use mesh::Mesh;

pub(super) use saved::is_saved_project;

pub(super) fn load(
    input: &[u8],
    filename: &str,
    unit: Option<StlUnit>,
    repair_saved_volumes: bool,
    presets: Option<&crate::LoadSettingsRequest<'_>>,
) -> Result<Vec<Mesh>, SliceError> {
    let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("stl")) {
        return stl(input, filename, unit).map(|mesh| vec![mesh]);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf")) {
        if is_saved_project(input, filename) {
            return saved::saved_project(input, unit, repair_saved_volumes, presets);
        }
        return plain(input, filename, unit);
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
        let meshes = plain(input, filename, None)?;
        return Ok(meshes
            .iter()
            .map(|mesh| its_volume(&mesh.vertices, &mesh.faces))
            .collect());
    }
    // Unit conversion decides from the repaired mesh volume over the
    // `Model.cpp:978,1016` thresholds (signed `its_volume` stats,
    // `TriangleMesh.cpp:61-64`): closed repairs return their solid
    // volume; retained open meshes use the signed volume of the
    // repaired triangles (`TriangleMesh.cpp:1479`).
    let (model, volume) = crate::stl::load(input)?;
    Ok(vec![repaired_volume(&model, volume, filename)?])
}

/// Solid volume for routes that read repaired mesh stats: the
/// closed-shell repair volume when present, else the signed
/// `its_volume` of the retained (open) repaired triangles
/// (`TriangleMesh.cpp:1479`).
fn repaired_volume(
    model: &crate::Model,
    volume: Option<f32>,
    filename: &str,
) -> Result<f32, SliceError> {
    match volume {
        Some(volume) => Ok(volume),
        None => {
            let mesh = mesh_from_model(model, filename, None)?;
            Ok(its_volume(&mesh.vertices, &mesh.faces))
        }
    }
}

/// Orientation scoring runs on the repaired mesh whatever its
/// topology (`Orient.cpp:625-636` has no closedness gate); the
/// returned volume is the repaired mesh's signed stats volume.
pub(super) fn load_orient_model(
    input: &[u8],
    filename: &str,
) -> Result<(crate::Model, f32), SliceError> {
    let (model, volume) = crate::stl::load(input)?;
    let volume = repaired_volume(&model, volume, filename)?;
    Ok((model, volume))
}

/// Orientation model for one plain mesh, with the plain
/// decomposition (`bbs_3mf.cpp:2337-2358`): the model is built from
/// the already-centered vertices with an identity volume
/// (`from_plain_model` runs no second centering), and the instance
/// is the loaded, grounded instance instead of the STL grounding default.
pub(super) fn orientation_model(mesh: &Mesh) -> crate::ImportedStl {
    crate::ImportedStl::from_plain_model(
        &mesh_model(mesh, [0.0; 3]),
        its_volume(&mesh.vertices, &mesh.faces),
        &mesh.name,
    )
    .with_plain_instances(mesh.plain_instances.clone())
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
    let (model, _solid_volume) = crate::stl::load(input)?;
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

fn plain(input: &[u8], filename: &str, unit: Option<StlUnit>) -> Result<Vec<Mesh>, SliceError> {
    // The project loader names, winds and centres each object
    // (bbs_3mf.cpp:2298-2304,5343; Model.cpp:2793-2808), applies the build
    // item (`_apply_transform`, :4464-4472) and folds the volume offset
    // into the instance (:2337-2358).
    let mut project = crate::load_project(input)?;
    let bbl_family = project.documents().bbl_family_3mf;
    let ground = !bbl_family;
    let settings_parse_error = project
        .documents()
        .project_settings_raw
        .embedded_parse_error()
        .map(str::to_owned);
    if ground
        && project
            .objects()
            .iter()
            .any(|object| object.instances().len() > 1)
    {
        let xml_names = plain_xml_names(input)?;
        let labels = BTreeMap::new();
        project.split_multi_instance_objects(&filename_stem(filename), &xml_names, &labels);
    }
    project
        .objects()
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let [volume] = object.volumes() else {
                return Err(unsupported(
                    "STL export requires one build item per model object",
                ));
            };
            let instances = object.instances();
            if instances.is_empty() {
                return Err(unsupported(
                    "STL export requires one build item per model object",
                ));
            }
            if instances
                .iter()
                .any(|instance| !instance.printable() || !instance.auto_drop())
            {
                return Err(unsupported(
                    "STL export requires a printable mesh with automatic bed placement",
                ));
            }
            if !object.name().is_empty() && !leaf_name(object.name()) {
                return Err(unsupported("STL export requires safe named 3MF objects"));
            }
            let vertices = volume
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            let faces = volume
                .mesh()
                .triangles()
                .iter()
                .map(|face| face.map(|index| index as usize))
                .collect();
            let transforms = instances
                .iter()
                .map(|instance| instance.transform().then(volume.transform()))
                .collect();
            let mut mesh = Mesh::plain(
                object.name().to_owned(),
                vertices,
                faces,
                transforms,
                ground,
            )?;
            mesh.input_file = filename.to_owned();
            if index == 0 {
                mesh.settings_parse_error = settings_parse_error.clone();
            }
            if let Some(unit) = unit
                && unit.scales_volume(its_volume(&mesh.vertices, &mesh.faces))
            {
                // convert_from_meters/imperial (Model.cpp:1003-1013/:1030-1041)
                // scale only sub-threshold objects, after the load grounded
                // them (OrcaSlicer.cpp:1978 before :4961-4972).
                // scale_mesh_after_creation (Model.cpp:1991-1998) scales the
                // geometry; the plain volume carries no offset to scale.
                let scale = unit.millimeter_scale();
                for point in &mut mesh.vertices {
                    *point = point.map(|value| value * scale);
                }
                mesh.unit_converted = true;
            }
            Ok(mesh)
        })
        .collect()
}

fn plain_xml_names(input: &[u8]) -> Result<BTreeMap<u32, String>, SliceError> {
    let mut archive =
        ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
    let relationships = archive
        .read(&PackagePath::entry(b"_rels/.rels")?)
        .map_err(SliceError::model_read)?;
    let relationships: Relationships = quick_xml::de::from_reader(relationships.as_slice())
        .map_err(|err| SliceError::model_read(invalid(err.to_string())))?;
    let model = relationships
        .resolve_required(&PackagePath::root(), MODEL_RELATIONSHIP_TYPE)
        .map_err(SliceError::model_read)?;
    let bytes = archive.read(&model).map_err(SliceError::model_read)?;
    let doc: ModelDocument<Option<serde::de::IgnoredAny>> =
        deserialize_xml(&bytes, XmlRole::Model).map_err(SliceError::model_read)?;
    Ok(doc
        .resources
        .objects
        .into_iter()
        .map(|object| (object.id, object.name))
        .collect())
}

fn filename_stem(filename: &str) -> String {
    let end = if filename.to_ascii_lowercase().ends_with(".3mf") {
        filename.len() - 4
    } else {
        filename
            .rfind('.')
            .filter(|index| *index > 0)
            .unwrap_or(filename.len())
    };
    filename[..end].to_owned()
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
