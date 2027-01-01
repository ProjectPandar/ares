//! `GLGizmoTextureDisplacement::select_visible_faces` (`:5296-5425`) and
//! `MeshRaycaster::get_unobscured_idxs` (`MeshUtils.cpp:506-551`).

use super::{Project, ProjectVolumeType};
use crate::Point3d;
use crate::SliceError;
use crate::project::facets_annotation::tree::{any_ray_hit, build_tree};
use crate::texture_displacement::{
    FacetsAnnotation, Transform3d, texture_displacement_volume_to_world,
};

const EPSILON: f64 = 1e-4;

fn linear(m: &Transform3d) -> [[f64; 3]; 3] {
    let c = m.to_column_major();
    [[c[0], c[4], c[8]], [c[1], c[5], c[9]], [c[2], c[6], c[10]]]
}

fn normal_matrix(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-30 {
        return m;
    }
    let inv = 1.0 / det;
    [
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
        ],
    ]
}

fn mul3(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(a: [f64; 3]) -> [f64; 3] {
    let len = dot(a, a).sqrt();
    if len > 1e-15 {
        [a[0] / len, a[1] / len, a[2] / len]
    } else {
        [0.0; 3]
    }
}

struct Part<'a> {
    id: u32,
    to_world: Transform3d,
    inverse: Option<Transform3d>,
    vertices: Vec<[f32; 3]>,
    indices: Vec<[u32; 3]>,
    tree: Vec<crate::project::facets_annotation::tree::Node>,
    rotation: [[f64; 3]; 3],
    scaling: [f64; 3],
    centroids: Vec<[f64; 3]>,
    facets: Vec<u32>,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl Project {
    /// Selects the front-facing, unoccluded triangles of the layer on every part, replacing its
    /// paint; returns how many are visible. 0 leaves the masks untouched.
    pub fn select_texture_visible_faces(
        &mut self,
        object_id: u32,
        slot: u8,
        eye: [f64; 3],
        forward: [f64; 3],
        ortho: bool,
    ) -> Result<usize, SliceError> {
        if slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        let object = self
            .objects
            .iter()
            .find(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let instance = object
            .instances()
            .first()
            .ok_or_else(|| SliceError::InvalidInput("No such instance".into()))?;
        let mut parts = Vec::new();
        for volume in object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        {
            let to_world = texture_displacement_volume_to_world(
                &volume.transform(),
                Some(&instance.transform()),
            );
            let lin = linear(&to_world);
            let (rotation, scaling_matrix) = crate::geometry::compute_rotation_scaling(lin);
            let scaling = [
                scaling_matrix[0][0].abs(),
                scaling_matrix[1][1].abs(),
                scaling_matrix[2][2].abs(),
            ];
            let mesh = volume.mesh();
            let vertices: Vec<[f32; 3]> = mesh
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            let indices = mesh.triangles().to_vec();
            let tree = build_tree(&vertices, &indices);
            parts.push(Part {
                id: volume.id(),
                to_world,
                inverse: to_world.try_inverse_affine(),
                vertices,
                indices,
                tree,
                rotation,
                scaling,
                centroids: Vec::new(),
                facets: Vec::new(),
                _marker: std::marker::PhantomData,
            });
        }
        for part in &mut parts {
            let normals = normal_matrix(linear(&part.to_world));
            for (facet, tri) in part.indices.iter().enumerate() {
                let a = part.vertices[tri[0] as usize].map(f64::from);
                let b = part.vertices[tri[1] as usize].map(f64::from);
                let c = part.vertices[tri[2] as usize].map(f64::from);
                let n_local = cross(
                    [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                    [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
                );
                let n_world = mul3(normals, n_local);
                if dot(n_world, n_world) < 1e-20 {
                    continue;
                }
                let centroid_local = [
                    (a[0] + b[0] + c[0]) / 3.0,
                    (a[1] + b[1] + c[1]) / 3.0,
                    (a[2] + b[2] + c[2]) / 3.0,
                ];
                let p = part.to_world.transform_point(Point3d::new(
                    centroid_local[0],
                    centroid_local[1],
                    centroid_local[2],
                ));
                let centroid_world = [p.x, p.y, p.z];
                let view_dir = if ortho {
                    forward
                } else {
                    [
                        centroid_world[0] - eye[0],
                        centroid_world[1] - eye[1],
                        centroid_world[2] - eye[2],
                    ]
                };
                if dot(n_world, view_dir) >= 0.0 {
                    continue;
                }
                part.centroids.push(centroid_world);
                part.facets.push(facet as u32);
            }
        }
        let mut visible_per_part: Vec<Vec<u32>> = vec![Vec::new(); parts.len()];
        let mut visible_total = 0usize;
        for (p, part) in parts.iter().enumerate() {
            for (index, centroid) in part.centroids.iter().enumerate() {
                let direction = if ortho {
                    [-forward[0], -forward[1], -forward[2]]
                } else {
                    normalize([
                        eye[0] - centroid[0],
                        eye[1] - centroid[1],
                        eye[2] - centroid[2],
                    ])
                };
                let obscured_by = |q: usize| -> bool {
                    let target = &parts[q];
                    let Some(inverse) = target.inverse else {
                        return false;
                    };
                    let origin = inverse.transform_point(Point3d::new(
                        centroid[0],
                        centroid[1],
                        centroid[2],
                    ));
                    let rot = target.rotation;
                    let local_dir = normalize([
                        rot[0][0] * direction[0]
                            + rot[1][0] * direction[1]
                            + rot[2][0] * direction[2],
                        rot[0][1] * direction[0]
                            + rot[1][1] * direction[1]
                            + rot[2][1] * direction[2],
                        rot[0][2] * direction[0]
                            + rot[1][2] * direction[1]
                            + rot[2][2] * direction[2],
                    ]);
                    let scaled = [
                        local_dir[0] * target.scaling[0],
                        local_dir[1] * target.scaling[1],
                        local_dir[2] * target.scaling[2],
                    ];
                    let start = [
                        origin.x + scaled[0] * EPSILON,
                        origin.y + scaled[1] * EPSILON,
                        origin.z + scaled[2] * EPSILON,
                    ];
                    any_ray_hit(
                        &target.vertices,
                        &target.indices,
                        &target.tree,
                        start,
                        scaled,
                    )
                };
                if obscured_by(p) {
                    continue;
                }
                let mut hidden = false;
                for q in 0..parts.len() {
                    if q != p && obscured_by(q) {
                        hidden = true;
                        break;
                    }
                }
                if !hidden {
                    visible_per_part[p].push(part.facets[index]);
                    visible_total += 1;
                }
            }
        }
        if visible_total == 0 {
            return Ok(0);
        }
        for (p, part) in parts.iter().enumerate() {
            let Some(volume) = self
                .objects
                .iter_mut()
                .find(|object| object.id() == object_id)
                .and_then(|object| {
                    object
                        .volumes_mut()
                        .iter_mut()
                        .find(|volume| volume.id() == part.id)
                })
            else {
                continue;
            };
            let count = volume.mesh().triangles().len();
            let mut states = vec![0u8; count];
            for &facet in &visible_per_part[p] {
                if (facet as usize) < count {
                    states[facet as usize] = 1;
                }
            }
            volume.mesh_mut().texture_displacement_facets[slot as usize] =
                FacetsAnnotation::from_states(&states);
        }
        Ok(visible_total)
    }
}
