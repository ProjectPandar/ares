use crate::Point3d;
use crate::project::{ProjectObject, ProjectVolume, ProjectVolumeType, StlUnit, Transform3d};

use super::{Face, FormatMesh, Mesh, SliceError, Vertex};
use crate::its_volume::its_volume;

pub(super) fn load_obj(
    input: &[u8],
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Vec<Mesh>, SliceError> {
    let volume = crate::project::obj::read(input, filename).map_err(SliceError::model_read)?;
    let volumes = vec![volume];
    let mut instances = vec![Transform3d::IDENTITY];
    ground(&volumes, &mut instances);
    Ok(vec![build_mesh(filename, &volumes, instances, unit)])
}

pub(super) fn load_amf(
    input: &[u8],
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Vec<Mesh>, SliceError> {
    let objects = crate::project::amf::read(input, filename)
        .map_err(|error| {
            SliceError::model_read(SliceError::InvalidInput(error.stderr_message().to_owned()))
        })?
        .objects;
    Ok(objects
        .iter()
        .map(|object| {
            let volumes = model_parts(object);
            let mut instances: Vec<Transform3d> = object
                .instances()
                .iter()
                .map(|instance| instance.transform())
                .collect();
            if instances.is_empty() {
                instances.push(Transform3d::IDENTITY);
            }
            ground(&volumes, &mut instances);
            build_mesh(object.name(), &volumes, instances, unit)
        })
        .collect())
}

pub(super) fn load_drc(
    input: &[u8],
    filename: &str,
    unit: Option<StlUnit>,
) -> Result<Vec<Mesh>, SliceError> {
    let volume = crate::project::drc::read(input, filename).map_err(SliceError::model_read)?;
    let volumes = vec![volume];
    let mut instances = vec![Transform3d::IDENTITY];
    ground(&volumes, &mut instances);
    Ok(vec![build_mesh(filename, &volumes, instances, unit)])
}

pub(super) fn solid_volumes(input: &[u8], filename: &str) -> Result<Vec<f32>, SliceError> {
    let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
    if extension
        .is_some_and(|ext| ext.eq_ignore_ascii_case("obj") || ext.eq_ignore_ascii_case("drc"))
    {
        let volume = if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("drc")) {
            crate::project::drc::read(input, filename)
        } else {
            crate::project::obj::read(input, filename)
        }
        .map_err(SliceError::model_read)?;
        return Ok(vec![object_solid_volume(
            &[volume],
            Some(Transform3d::IDENTITY),
        )]);
    }
    let objects = crate::project::amf::read(input, filename)
        .map_err(|error| {
            SliceError::model_read(SliceError::InvalidInput(error.stderr_message().to_owned()))
        })?
        .objects;
    Ok(objects
        .iter()
        .map(|object| {
            object_solid_volume(
                &model_parts(object),
                object
                    .instances()
                    .first()
                    .map(|instance| instance.transform()),
            )
        })
        .collect())
}

fn model_parts(object: &ProjectObject) -> Vec<ProjectVolume> {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .cloned()
        .collect()
}

fn ground(volumes: &[ProjectVolume], instances: &mut [Transform3d]) {
    let Some(first) = instances.first().copied() else {
        return;
    };
    let mut min_z = f64::INFINITY;
    for volume in volumes {
        let transform = first.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            min_z = min_z.min(transform.transform_point(*vertex).z);
        }
    }
    if min_z.is_finite() && min_z != 0.0 {
        for instance in instances {
            *instance = instance.pretranslated(Point3d::new(0.0, 0.0, -min_z));
        }
    }
}

fn object_solid_volume(volumes: &[ProjectVolume], first: Option<Transform3d>) -> f32 {
    let instance_det = first.map_or(1.0, |transform| transform.linear_determinant().abs());
    volumes.iter().fold(0.0f32, |total, volume| {
        let vertices = volume_vertices(volume);
        let faces = volume_faces(volume);
        let stat = f64::from(its_volume(&vertices, faces.iter().copied()))
            * volume.transform().linear_determinant().abs()
            * instance_det;
        total + stat as f32
    })
}

fn build_mesh(
    name: &str,
    volumes: &[ProjectVolume],
    instances: Vec<Transform3d>,
    unit: Option<StlUnit>,
) -> Mesh {
    let solid_volume = object_solid_volume(volumes, instances.first().copied());
    let scale = unit.filter(|unit| unit.scales_volume(solid_volume));
    let (vertices, faces, volume_transform) = if let [volume] = volumes {
        let (vertices, transform) = volume_geometry(volume, scale);
        (vertices, volume_faces(volume), transform)
    } else {
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        for volume in volumes {
            let (local, transform) = volume_geometry(volume, scale);
            let base = vertices.len();
            vertices.extend(local.iter().map(|point| transform_vertex(point, transform)));
            faces.extend(
                volume_faces(volume)
                    .into_iter()
                    .map(|face| face.map(|index| base + index)),
            );
        }
        (vertices, faces, Transform3d::IDENTITY)
    };
    let matrix = volume_transform.to_column_major();
    Mesh {
        name: name.to_owned(),
        vertices,
        faces,
        center: [matrix[12], matrix[13], matrix[14]],
        offset: [0.0; 3],
        unit_converted: scale.is_some(),
        plain_instances: Vec::new(),
        format: Some(FormatMesh {
            volume: volume_transform,
            instances,
        }),
        input_file: name.to_owned(),
        from_saved_project: false,
        bbl_family: false,
        settings_parse_error: None,
    }
}

fn volume_geometry(volume: &ProjectVolume, scale: Option<StlUnit>) -> (Vec<Vertex>, Transform3d) {
    let mut vertices = volume_vertices(volume);
    let mut transform = volume.transform();
    if let Some(unit) = scale {
        let factor = unit.millimeter_scale();
        for vertex in &mut vertices {
            *vertex = vertex.map(|value| value * factor);
        }
        transform = scale_translation(transform, f64::from(factor));
    }
    (vertices, transform)
}

fn volume_vertices(volume: &ProjectVolume) -> Vec<Vertex> {
    volume
        .mesh()
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect()
}

fn volume_faces(volume: &ProjectVolume) -> Vec<Face> {
    volume
        .mesh()
        .triangles()
        .iter()
        .map(|triangle| triangle.map(|index| index as usize))
        .collect()
}

fn scale_translation(transform: Transform3d, factor: f64) -> Transform3d {
    let matrix = transform.to_column_major();
    transform.without_translation().pretranslated(Point3d::new(
        matrix[12] * factor,
        matrix[13] * factor,
        matrix[14] * factor,
    ))
}

fn transform_vertex(point: &Vertex, transform: Transform3d) -> Vertex {
    let matrix = transform.to_column_major();
    std::array::from_fn(|row| {
        (f64::from(point[0]) * matrix[row]
            + f64::from(point[1]) * matrix[4 + row]
            + f64::from(point[2]) * matrix[8 + row]
            + matrix[12 + row]) as f32
    })
}
