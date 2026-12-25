mod formats;
mod mesh;
mod saved;

use super::{Face, SliceError, Vertex, leaf_name, unsupported};
use crate::its_volume::its_volume;
use crate::project::PlainInstance;
use crate::project::export::geometry::load::{PreparedPlain, plain_loaded_object, prepare_plain};

pub(crate) use mesh::{FormatMesh, Mesh};

pub(super) use saved::{
    is_empty_saved_project, is_saved_project, saved_arranged_meshes, saved_export,
    saved_export_from_project, saved_meshes,
};

pub(super) fn load(
    input: &[u8],
    filename: &str,
    repair_saved_volumes: bool,
    presets: Option<&crate::LoadSettingsRequest<'_>>,
) -> Result<Vec<Mesh>, SliceError> {
    let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
    if extension
        .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"))
    {
        return stl(input, filename).map(|mesh| vec![mesh]);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf")) {
        if is_saved_project(input, filename) {
            return saved::saved_project(input, filename, repair_saved_volumes, presets);
        }
        return plain(input, filename);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("obj")) {
        return formats::load_obj(input, filename);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("amf")) {
        return formats::load_amf(input, filename);
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("drc")) {
        return formats::load_drc(input, filename);
    }
    Err(unsupported(
        "STL export expects STL, plain 3MF, OBJ, AMF, or DRC input",
    ))
}

pub(super) fn set_source_path(meshes: &mut [Mesh], path: Option<&str>) {
    let Some(path) = path else { return };
    for mesh in meshes.iter_mut().filter(|mesh| mesh.format.is_some()) {
        mesh.input_file = path.to_owned();
    }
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
pub(super) fn plain_cli_model(input: &[u8], filename: &str) -> Result<crate::CliModel, SliceError> {
    let PreparedPlain {
        mut project,
        bbl_family,
        ..
    } = prepare_plain(input, filename)?;
    if !bbl_family {
        project.ensure_import_objects_on_bed();
    }
    Ok(crate::CliModel::Plain(Box::new(project), None))
}

pub(super) fn orientation_model(mesh: &Mesh) -> crate::ImportedStl {
    if let Some(format) = &mesh.format {
        let model = crate::ImportedStl::from_format(
            (&mesh.vertices, &mesh.faces, format.volume),
            its_volume(&mesh.vertices, mesh.faces.iter().copied()),
            &mesh.name,
            &format.instances,
        );
        return if mesh.plain_instances.is_empty() {
            model
        } else {
            model.with_plain_instances(mesh.plain_instances.clone())
        };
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
    Mesh::imported(filename.to_owned(), vertices, faces, [0.0; 3])
}

fn stl(input: &[u8], filename: &str) -> Result<Mesh, SliceError> {
    let loaded = load_stl_export_model(input, filename)?;
    mesh_from_model(&loaded, filename)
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
    let mesh = Mesh::imported(filename.to_owned(), vertices, faces, [0.0; 3])?;
    Ok(mesh)
}

fn plain(input: &[u8], filename: &str) -> Result<Vec<Mesh>, SliceError> {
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
            let (vertices, faces, instances, volume_transform) = if let [volume] = loaded.volumes {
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
                        transform: instance.transform,
                        printable: instance.printable,
                        auto_drop: instance.auto_drop,
                    })
                    .collect();
                (vertices, faces, instances, Some(volume.transform()))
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
                (vertices, faces, instances, None)
            };
            let mut mesh = Mesh::plain(
                object.name().to_owned(),
                (vertices, faces),
                instances,
                volume_transform,
                ground,
            )?;
            mesh.input_file = filename.to_owned();
            if index == 0 {
                mesh.settings_parse_error = settings_parse_error.clone();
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
