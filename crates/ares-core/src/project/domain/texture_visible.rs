//! `GLGizmoTextureDisplacement::select_visible_faces` (`:5296-5425`) and
//! `MeshRaycaster::get_unobscured_idxs` (`MeshUtils.cpp:506-551`).

use super::{Project, ProjectVolumeType};
use crate::Point3d;
use crate::SliceError;
use crate::geometry::ray_triangle::{cross3, dot3, sub3};
use crate::project::facets_annotation::tree::{RayHitQuery, any_ray_hit, build_tree};
use crate::texture_displacement::{
    FacetsAnnotation, Transform3d, texture_displacement_volume_to_world,
};

const EPSILON: f64 = 1e-4;

#[derive(Clone, Copy, Debug)]
pub struct TextureView {
    pub eye: [f64; 3],
    pub forward: [f64; 3],
    pub ortho: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TextureTarget {
    pub object: u32,
    pub instance: usize,
    pub slot: u8,
}

fn linear(m: &Transform3d) -> [[f64; 3]; 3] {
    let c = m.to_column_major();
    [[c[0], c[4], c[8]], [c[1], c[5], c[9]], [c[2], c[6], c[10]]]
}

fn normal_matrix(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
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

fn normalize(a: [f64; 3]) -> [f64; 3] {
    let len = dot3(a, a).sqrt();
    [a[0] / len, a[1] / len, a[2] / len]
}

fn average_edge_length(vertices: &[[f32; 3]], indices: &[[u32; 3]]) -> f32 {
    if indices.is_empty() {
        return 0.0;
    }
    let mut total = 0.0f64;
    let distance = |a: [f32; 3], b: [f32; 3]| {
        let d = sub3(a.map(f64::from), b.map(f64::from));
        dot3(d, d).sqrt()
    };
    for tri in indices {
        let a = vertices[tri[0] as usize];
        let b = vertices[tri[1] as usize];
        let c = vertices[tri[2] as usize];
        total += distance(a, b) + distance(a, c) + distance(b, c);
    }
    (total / (3.0 * indices.len() as f64)) as f32
}

struct Part {
    id: u32,
    to_world: Transform3d,
    inverse: Transform3d,
    vertices: Vec<[f32; 3]>,
    indices: Vec<[u32; 3]>,
    tree: Vec<crate::project::facets_annotation::tree::Node>,
    direction_to_camera_mesh: [f64; 3],
    eps: f64,
}

impl Part {
    fn obscures(&self, centroid: [f64; 3]) -> bool {
        let origin =
            self.inverse
                .transform_point(Point3d::new(centroid[0], centroid[1], centroid[2]));
        let dir = self.direction_to_camera_mesh;
        let start = [
            origin.x + dir[0] * EPSILON,
            origin.y + dir[1] * EPSILON,
            origin.z + dir[2] * EPSILON,
        ];
        let query = RayHitQuery {
            vertices: &self.vertices,
            indices: &self.indices,
            nodes: &self.tree,
            eps: self.eps,
        };
        any_ray_hit(&query, start, dir)
    }

    fn front_facing(&self, view: TextureView) -> Vec<(u32, [f64; 3])> {
        let normals = normal_matrix(linear(&self.to_world));
        let mut out = Vec::new();
        for (facet, tri) in self.indices.iter().enumerate() {
            let a = self.vertices[tri[0] as usize].map(f64::from);
            let b = self.vertices[tri[1] as usize].map(f64::from);
            let c = self.vertices[tri[2] as usize].map(f64::from);
            let n_world = mul3(normals, cross3(sub3(b, a), sub3(c, a)));
            if dot3(n_world, n_world) < 1e-20 {
                continue;
            }
            let centroid = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            let p =
                self.to_world
                    .transform_point(Point3d::new(centroid[0], centroid[1], centroid[2]));
            let centroid_world = [p.x, p.y, p.z];
            let view_dir = if view.ortho {
                view.forward
            } else {
                sub3(centroid_world, view.eye)
            };
            if dot3(n_world, view_dir) >= 0.0 {
                continue;
            }
            let rounded = [
                f64::from(centroid_world[0] as f32),
                f64::from(centroid_world[1] as f32),
                f64::from(centroid_world[2] as f32),
            ];
            out.push((facet as u32, rounded));
        }
        out
    }
}

fn visible_facets(parts: &[Part], p: usize, view: TextureView) -> Vec<u32> {
    let mut out = Vec::new();
    for (facet, centroid) in parts[p].front_facing(view) {
        if parts[p].obscures(centroid) {
            continue;
        }
        if (0..parts.len()).any(|q| q != p && parts[q].obscures(centroid)) {
            continue;
        }
        out.push(facet);
    }
    out
}

impl Project {
    fn visible_parts(
        &self,
        object_id: u32,
        instance_index: usize,
        direction_to_camera: [f64; 3],
    ) -> Result<Vec<Part>, SliceError> {
        let object = self
            .objects
            .iter()
            .find(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let instance = object
            .instances()
            .get(instance_index)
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
            let (rotation, scaling_matrix) =
                crate::geometry::compute_rotation_scaling(linear(&to_world));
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
            let l = f64::from(average_edge_length(&vertices, &indices));
            let eps = if l > 0.0 { 0.000001 * l * l } else { 0.000001 };
            let rotated = [
                rotation[0][0] * direction_to_camera[0]
                    + rotation[1][0] * direction_to_camera[1]
                    + rotation[2][0] * direction_to_camera[2],
                rotation[0][1] * direction_to_camera[0]
                    + rotation[1][1] * direction_to_camera[1]
                    + rotation[2][1] * direction_to_camera[2],
                rotation[0][2] * direction_to_camera[0]
                    + rotation[1][2] * direction_to_camera[1]
                    + rotation[2][2] * direction_to_camera[2],
            ];
            let local_dir = normalize(rotated);
            let direction_to_camera_mesh = [
                local_dir[0] * scaling[0],
                local_dir[1] * scaling[1],
                local_dir[2] * scaling[2],
            ];
            parts.push(Part {
                id: volume.id(),
                to_world,
                inverse: to_world.try_inverse_affine().ok_or_else(|| {
                    SliceError::InvalidInput("Cannot invert the part transform".into())
                })?,
                vertices,
                indices,
                tree,
                direction_to_camera_mesh,
                eps,
            });
        }
        Ok(parts)
    }

    /// Selects the front-facing, unoccluded triangles of the layer on every part, replacing its
    /// paint; returns how many are visible. 0 leaves the masks untouched.
    pub fn select_texture_visible_faces(
        &mut self,
        target: TextureTarget,
        view: TextureView,
    ) -> Result<usize, SliceError> {
        if target.slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        let direction = [-view.forward[0], -view.forward[1], -view.forward[2]];
        let parts = self.visible_parts(target.object, target.instance, direction)?;
        let visible: Vec<Vec<u32>> = (0..parts.len())
            .map(|p| visible_facets(&parts, p, view))
            .collect();
        let visible_total: usize = visible.iter().map(Vec::len).sum();
        if visible_total == 0 {
            return Ok(0);
        }
        for (p, part) in parts.iter().enumerate() {
            let volume = self
                .objects
                .iter_mut()
                .find(|object| object.id() == target.object)
                .and_then(|object| {
                    object
                        .volumes_mut()
                        .iter_mut()
                        .find(|volume| volume.id() == part.id)
                })
                .expect("part exists");
            let mut states = vec![0u8; volume.mesh().triangles().len()];
            for &facet in &visible[p] {
                states[facet as usize] = 1;
            }
            volume.mesh_mut().texture_displacement_facets[target.slot as usize] =
                FacetsAnnotation::from_states(&states);
        }
        Ok(visible_total)
    }
}
