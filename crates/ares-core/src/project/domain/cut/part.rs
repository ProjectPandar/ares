use super::super::{
    Point3d, ProjectMesh, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use super::connector;
use crate::geometry::cut_mesh::CutMesh;

pub(super) struct CutPart {
    pub(super) volume: ProjectVolume,
    pub(super) uncentered_min_z: f64,
}

impl CutPart {
    pub(super) fn new(
        mut part: CutMesh,
        from_cut: Transform3d,
        source: &ProjectVolume,
        volume_id: u32,
    ) -> Self {
        // `add_cut_volume` transforms the mesh back before `add_volume` centers it.
        for point in &mut part.vertices {
            let [x, y, z] = point.map(f64::from);
            *point = cut_vertex(from_cut, Point3d::new(x, y, z));
        }
        Self::centered(
            part,
            volume_id,
            &source.source_model_path,
            (
                source.name.clone(),
                source.volume_type,
                source.region_overrides.clone(),
            ),
        )
    }

    pub(super) fn centered(
        part: CutMesh,
        volume_id: u32,
        source_path: &str,
        (name, kind, overrides): (String, ProjectVolumeType, crate::RegionOptionOverrides),
    ) -> Self {
        let (mesh, center, min_z) = centered_mesh(part);
        let volume_transform = Transform3d::IDENTITY.pretranslated(center);
        let mut volume = ProjectVolume::new(
            source_path.to_owned(),
            volume_id,
            mesh,
            volume_transform,
            (name, kind, overrides, Transform3d::IDENTITY),
        );
        volume.paint_origin = Some(center);
        Self {
            volume,
            uncentered_min_z: min_z,
        }
    }
}

pub(super) fn placed_min_z(volume: &ProjectVolume, rotation: Transform3d) -> f64 {
    // `ensure_on_bed` measures the mesh after resetting the instance rotation
    // (`ModelObject::update_min_max_z`, `Model.cpp:1657-1685`).
    let matrix = rotation.then(volume.transform);
    let m = matrix.as_matrix();
    let row_z = [m[2][0], m[2][1], m[2][2]];
    let shift_z = m[2][3];
    let min_z = volume
        .mesh
        .vertices()
        .iter()
        .fold(f64::MAX, |min_z, vertex| {
            let z = row_z[0] * vertex.x + row_z[1] * vertex.y + row_z[2] * vertex.z;
            min_z.min(z)
        });
    min_z + shift_z
}

pub(super) fn centered_mesh(
    CutMesh {
        mut vertices,
        triangles,
    }: CutMesh,
) -> (ProjectMesh, Point3d, f64) {
    let (center, min_z) = center_vertices(&mut vertices);
    let vertices = vertices.into_iter().map(connector::point).collect();
    (
        ProjectMesh::new(vertices, triangles, Vec::new()),
        center,
        min_z,
    )
}

pub(super) fn center_vertices(vertices: &mut [[f32; 3]]) -> (Point3d, f64) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in vertices.iter() {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let center = std::array::from_fn(|axis| (f64::from(min[axis]) + f64::from(max[axis])) * 0.5);
    let [cx, cy, cz] = center.map(|coordinate| coordinate as f32);
    for [x, y, z] in vertices {
        *x -= cx;
        *y -= cy;
        *z -= cz;
    }
    (
        Point3d::new(center[0], center[1], center[2]),
        f64::from(min[2]),
    )
}

pub(super) fn cut_vertex(frame: Transform3d, point: Point3d) -> [f32; 3] {
    // `its_transform` widens the mesh vertex before applying its double affine matrix.
    let point = Point3d::new(
        f64::from(point.x as f32),
        f64::from(point.y as f32),
        f64::from(point.z as f32),
    );
    let Point3d { x, y, z } = frame.transform_point(point);
    [x as f32, y as f32, z as f32]
}

/// `merge_solid_parts_inside_object` (`CutUtils.cpp:422-447`): merge and rename the solid parts.
pub(super) fn merge_solid_parts(volumes: Vec<ProjectVolume>) -> Vec<ProjectVolume> {
    let has_solid = volumes.iter().any(|volume| {
        volume.volume_type == ProjectVolumeType::ModelPart && volume.cut_connector.is_none()
    });
    if !has_solid {
        return volumes;
    }
    let mut mesh = CutMesh::default();
    let mut others = Vec::new();
    let mut source_path = String::new();
    for volume in volumes {
        if volume.volume_type == ProjectVolumeType::ModelPart && volume.cut_connector.is_none() {
            if source_path.is_empty() {
                source_path = volume.source_model_path.clone();
            }
            let base = mesh.vertices.len() as u32;
            for vertex in volume.mesh.vertices() {
                let point = volume.transform.transform_point(*vertex);
                mesh.vertices
                    .push([point.x as f32, point.y as f32, point.z as f32]);
            }
            for [a, b, c] in volume.mesh.triangles() {
                mesh.triangles.push([a + base, b + base, c + base]);
            }
        } else {
            others.push(volume);
        }
    }
    let (centered, center, _) = centered_mesh(mesh);
    let merged = ProjectVolume::new(
        source_path,
        0,
        centered,
        Transform3d::IDENTITY.pretranslated(center),
        (
            String::new(),
            ProjectVolumeType::ModelPart,
            Default::default(),
            Transform3d::IDENTITY,
        ),
    );
    let mut out = others;
    out.push(merged);
    let rank = |kind: ProjectVolumeType| match kind {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    };
    out.sort_by_key(|volume| rank(volume.volume_type));
    out
}

pub(super) fn collapse_single_volume(result: &mut ProjectObject) {
    if result.volumes.len() != 1 {
        return;
    }
    let transform = result.volumes[0].transform();
    for instance in result
        .instances
        .iter_mut()
        .chain(&mut result.import_instances)
    {
        instance.transform = instance.transform.then(transform);
    }
    result.volumes[0].set_transform_and_preparation(Transform3d::IDENTITY);
}
