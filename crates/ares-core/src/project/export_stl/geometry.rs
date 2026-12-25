mod formats;
mod mesh;
mod saved;

use super::super::StlUnit;
use super::{Face, SliceError, Vertex, leaf_name, unsupported};
use crate::its_volume::its_volume;
use crate::project::PlainInstance;
use crate::project::export::geometry::load::{PreparedPlain, plain_loaded_object, prepare_plain};

pub(crate) use mesh::{FormatMesh, Mesh};

pub(super) use saved::{
    is_empty_saved_project, is_saved_project, saved_export, saved_export_from_project, saved_meshes,
};

pub(super) fn load(
    input: &[u8],
    filename: &str,
    unit: Option<StlUnit>,
    repair_saved_volumes: bool,
    presets: Option<&crate::LoadSettingsRequest<'_>>,
) -> Result<Vec<Mesh>, SliceError> {
    let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
    if extension
        .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"))
    {
        return stl(input, filename, unit).map(|mesh| vec![mesh]);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf")) {
        if is_saved_project(input, filename) {
            return saved::saved_project(input, filename, unit, repair_saved_volumes, presets);
        }
        return plain(input, filename, unit);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("obj")) {
        return formats::load_obj(input, filename, unit);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("amf")) {
        return formats::load_amf(input, filename, unit);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("drc")) {
        return formats::load_drc(input, filename, unit);
    }
    Err(unsupported(if unit.is_some() {
        "STL unit conversion requires STL, plain 3MF, OBJ, AMF, or DRC input"
    } else {
        "STL export expects STL, plain 3MF, OBJ, AMF, or DRC input"
    }))
}

pub(super) fn set_source_path(meshes: &mut [Mesh], path: Option<&str>) {
    let Some(path) = path else { return };
    for mesh in meshes.iter_mut().filter(|mesh| mesh.format.is_some()) {
        mesh.input_file = path.to_owned();
    }
}

pub(super) fn solid_volumes(input: &[u8], filename: &str) -> Result<Vec<f32>, SliceError> {
    let is_format = filename.rsplit_once('.').is_some_and(|(_, ext)| {
        ext.eq_ignore_ascii_case("obj")
            || ext.eq_ignore_ascii_case("amf")
            || ext.eq_ignore_ascii_case("drc")
    });
    if is_format {
        return formats::solid_volumes(input, filename);
    }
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
            .map(|mesh| its_volume(&mesh.vertices, mesh.faces.iter().copied()))
            .collect());
    }
    // Unit conversion decides from the repaired its_volume stat
    // (`TriangleMesh.cpp:224,1479`; `Model.cpp:978,1016`).
    let loaded = load_stl_export_model(input, filename)?;
    Ok(vec![loaded.volume])
}

/// Orientation scoring runs on the repaired mesh whatever its
/// topology (`Orient.cpp:625-636` has no closedness gate); the
/// returned volume is the repaired mesh's signed stats volume.
pub(super) fn load_orient_model(
    input: &[u8],
    filename: &str,
) -> Result<crate::stl::LoadedStl, SliceError> {
    load_stl_export_model(input, filename)
}

/// Orientation model for one plain mesh, with the plain
/// decomposition (`bbs_3mf.cpp:2337-2358`): the model is built from
/// the already-centered vertices with an identity volume
/// (`from_plain_model` runs no second centering), and the instance
/// is the loaded, grounded instance instead of the STL grounding default.
pub(super) fn orientation_model(mesh: &Mesh) -> crate::ImportedStl {
    if let Some(format) = &mesh.format {
        return crate::ImportedStl::from_format(
            (&mesh.vertices, &mesh.faces, format.volume),
            its_volume(&mesh.vertices, mesh.faces.iter().copied()),
            &mesh.name,
            &format.instances,
        );
    }
    crate::ImportedStl::from_plain_model(
        &mesh_model(mesh, [0.0; 3]),
        its_volume(&mesh.vertices, mesh.faces.iter().copied()),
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

pub(super) fn load_imported_stl(
    model: &crate::ImportedStl,
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Mesh, SliceError> {
    let volume = model.volume();
    let mesh = volume.mesh();
    let matrix = volume.transform().to_column_major();
    let center = [matrix[12], matrix[13], matrix[14]];
    let vertices = mesh
        .vertices()
        .iter()
        .map(|point| {
            [
                (point.x + center[0]) as f32,
                (point.y + center[1]) as f32,
                (point.z + center[2]) as f32,
            ]
        })
        .collect();
    let faces = mesh
        .triangles()
        .iter()
        .map(|face| face.map(|index| index as usize))
        .collect();
    let mut out = Mesh::imported(filename.to_owned(), vertices, faces, [0.0; 3])?;
    if let Some(unit) = unit {
        let scale = unit.millimeter_scale();
        for point in &mut out.vertices {
            *point = point.map(|value| value * scale);
        }
        out.center = out.center.map(|value| value * f64::from(scale));
        out.unit_converted = true;
    }
    Ok(out)
}

fn stl(input: &[u8], filename: &str, unit: Option<StlUnit>) -> Result<Mesh, SliceError> {
    let loaded = load_stl_export_model(input, filename)?;
    mesh_from_model(&loaded, filename, unit)
}

fn load_stl_export_model(
    input: &[u8],
    filename: &str,
) -> Result<crate::stl::LoadedStl, SliceError> {
    let is_oltp = filename
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("oltp"));
    let loaded = if is_oltp {
        crate::stl::load_oltp(input)
            .map_err(|_| SliceError::InvalidInput("Loading of a model file failed.".to_owned()))?
    } else {
        crate::stl::load(input)?
    };
    Ok(loaded)
}

pub(super) fn mesh_from_model(
    loaded: &crate::stl::LoadedStl,
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Mesh, SliceError> {
    if loaded.has_non_finite_vertex() {
        return Err(SliceError::NonFiniteStlGeometry);
    }
    let vertices = loaded.vertices.clone();
    let faces = loaded
        .triangles
        .iter()
        .map(|face| face.map(|index| index as usize))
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
    let PreparedPlain {
        project,
        bbl_family,
        published,
        settings_parse_error,
        ..
    } = prepare_plain(input, filename)?;
    let ground = !bbl_family;
    project
        .objects()
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let loaded = plain_loaded_object(object, ground && !published)?;
            if !object.name().is_empty() && !leaf_name(object.name()) {
                return Err(unsupported("STL export requires safe named 3MF objects"));
            }
            let (vertices, faces, instances) = if let [volume] = loaded.volumes {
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
                let instances = loaded
                    .instances
                    .iter()
                    .map(|instance| PlainInstance {
                        transform: instance.transform.then(volume.transform()),
                        printable: instance.printable,
                        auto_drop: instance.auto_drop,
                    })
                    .collect();
                (vertices, faces, instances)
            } else {
                let (vertices, faces) = multi_volume_geometry(loaded.volumes);
                let instances = loaded
                    .instances
                    .iter()
                    .map(|instance| PlainInstance {
                        transform: instance.transform,
                        printable: instance.printable,
                        auto_drop: instance.auto_drop,
                    })
                    .collect();
                (vertices, faces, instances)
            };
            let mut mesh =
                Mesh::plain(object.name().to_owned(), vertices, faces, instances, ground)?;
            mesh.input_file = filename.to_owned();
            if index == 0 {
                mesh.settings_parse_error = settings_parse_error.clone();
            }
            if let Some(unit) = unit
                && unit.scales_volume(its_volume(&mesh.vertices, mesh.faces.iter().copied()))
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

fn multi_volume_geometry(volumes: &[crate::ProjectVolume]) -> (Vec<Vertex>, Vec<Face>) {
    let parts = volumes
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
        .map(|volume| {
            let vertices = volume
                .mesh()
                .vertices()
                .iter()
                .map(|p| {
                    let point = volume.transform().transform_point(*p);
                    [point.x as f32, point.y as f32, point.z as f32]
                })
                .collect::<Vec<_>>();
            let faces = volume
                .mesh()
                .triangles()
                .iter()
                .map(|face| face.map(|index| index as usize))
                .collect::<Vec<_>>();
            (vertices, faces)
        });
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    for (part_vertices, part_faces) in parts {
        let base = vertices.len();
        vertices.extend(part_vertices);
        faces.extend(
            part_faces
                .into_iter()
                .map(|face| face.map(|index| base + index)),
        );
    }
    (vertices, faces)
}
