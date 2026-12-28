use crate::Point3d;
use crate::project::{ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d};

use super::{Face, FormatMesh, Mesh, SliceError, Vertex};

pub(super) fn load_obj(input: &[u8], filename: &str) -> Result<Vec<Mesh>, SliceError> {
    let volume = crate::project::obj::read(input, filename).map_err(SliceError::model_read)?;
    let volumes = vec![volume];
    let mut instances = vec![Transform3d::IDENTITY];
    ground(&volumes, &mut instances);
    Ok(vec![build_mesh(filename, &volumes, instances)])
}

pub(super) fn load_amf(input: &[u8], filename: &str) -> Result<Vec<Mesh>, SliceError> {
    let loaded = crate::project::amf::read(input, filename).map_err(|error| {
        SliceError::model_read(SliceError::InvalidInput(error.stderr_message().to_owned()))
    })?;
    let use_inches = loaded.use_inches;
    let objects = loaded.objects;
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
            if !use_inches {
                ground(&volumes, &mut instances);
            }
            let mut mesh = build_mesh(object.name(), &volumes, instances);
            mesh.bbl_family = use_inches;
            mesh
        })
        .collect())
}

pub(super) fn load_drc(input: &[u8], filename: &str) -> Result<Vec<Mesh>, SliceError> {
    let volume = crate::project::drc::read(input, filename).map_err(SliceError::model_read)?;
    let volumes = vec![volume];
    let mut instances = vec![Transform3d::IDENTITY];
    ground(&volumes, &mut instances);
    Ok(vec![build_mesh(filename, &volumes, instances)])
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

fn build_mesh(name: &str, volumes: &[ProjectVolume], instances: Vec<Transform3d>) -> Mesh {
    let (vertices, faces, volume_transform) = if let [volume] = volumes {
        (
            volume_vertices(volume),
            volume_faces(volume),
            volume.transform(),
        )
    } else {
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        for volume in volumes {
            let local = volume_vertices(volume);
            let transform = volume.transform();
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

fn transform_vertex(point: &Vertex, transform: Transform3d) -> Vertex {
    let matrix = transform.to_column_major();
    std::array::from_fn(|row| {
        (f64::from(point[0]) * matrix[row]
            + f64::from(point[1]) * matrix[4 + row]
            + f64::from(point[2]) * matrix[8 + row]
            + matrix[12 + row]) as f32
    })
}
