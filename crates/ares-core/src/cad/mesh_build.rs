//! Welds tessellated CAD triangles into centered `ProjectVolume`s preserving
//! relative assembly positions (`STEP.cpp:660-685`).

use std::collections::HashMap;

use crate::{Point3d, ProjectMesh, ProjectVolume, ProjectVolumeType, SliceError, Transform3d};

use ares_cad::NamedMesh;

pub(super) fn build_volumes(
    source_path: &str,
    meshes: Vec<NamedMesh>,
) -> Result<(Vec<ProjectVolume>, f64), SliceError> {
    let mut volumes = Vec::with_capacity(meshes.len());
    let mut overall_min = [f64::INFINITY; 3];
    let mut overall_max = [f64::NEG_INFINITY; 3];

    for named in meshes {
        let (vertices, triangles) = index_vertices(&named.triangles);
        if triangles.is_empty() {
            continue;
        }
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &[x, y, z] in &vertices {
            let p = [x, y, z];
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
                overall_min[axis] = overall_min[axis].min(p[axis]);
                overall_max[axis] = overall_max[axis].max(p[axis]);
            }
        }
        let raw_f32: Vec<[f32; 3]> = vertices
            .iter()
            .map(|[x, y, z]| [*x as f32, *y as f32, *z as f32])
            .collect();
        let loaded_volume = crate::its_volume::its_volume(&raw_f32, triangles.iter().copied());
        let center: [f64; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
        let centered_vertices = vertices
            .into_iter()
            .map(|[x, y, z]| Point3d::new(x - center[0], y - center[1], z - center[2]))
            .collect();
        let volume_transform =
            Transform3d::IDENTITY.pretranslated(Point3d::new(center[0], center[1], center[2]));
        let volume_id = volumes.len() as u32;
        let mut mesh = ProjectMesh::new(centered_vertices, triangles, Vec::new());
        mesh.stats_volume = Some(loaded_volume);
        volumes.push(ProjectVolume::new(
            source_path.to_owned(),
            volume_id,
            mesh,
            volume_transform,
            (
                named.name,
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        ));
    }

    if volumes.is_empty() {
        return Err(SliceError::InvalidInput(
            "Meshing of a model file failed or no valid shape.".to_owned(),
        ));
    }

    let object_center: [f64; 3] =
        std::array::from_fn(|axis| (overall_min[axis] + overall_max[axis]) * 0.5);
    for volume in &mut volumes {
        let shifted = volume.transform().pretranslated(Point3d::new(
            -object_center[0],
            -object_center[1],
            -object_center[2],
        ));
        volume.set_transform_and_preparation(shifted);
    }
    let ground_z = object_center[2] - overall_min[2];
    Ok((volumes, ground_z))
}

fn index_vertices(raw_triangles: &[[[f64; 3]; 3]]) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut lookup: HashMap<[u64; 3], u32> = HashMap::new();
    let mut triangles = Vec::with_capacity(raw_triangles.len());
    for tri in raw_triangles {
        let ids = tri.map(|p| {
            // Quantize to 1e-7 mm (~f32 sub-micron precision) so shared boundary
            // samples weld cleanly across adjacent faces.
            let key = [quant_key(p[0]), quant_key(p[1]), quant_key(p[2])];
            *lookup.entry(key).or_insert_with(|| {
                let id = vertices.len() as u32;
                vertices.push(p);
                id
            })
        });
        if ids[0] != ids[1] && ids[1] != ids[2] && ids[2] != ids[0] {
            triangles.push(ids);
        }
    }
    (vertices, triangles)
}

fn quant_key(value: f64) -> u64 {
    let q = (value * 1e7).round() as i64;
    q as u64
}
