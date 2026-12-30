use super::features;
use super::topology::{self, Topology};
use super::types::{SurfaceFeature, Vec3};
use crate::{Point3d, Transform3d};
use std::borrow::Cow;

const UNVISITED: u32 = u32::MAX;

pub struct Measuring<'a> {
    pub(super) vertices: Cow<'a, [Point3d]>,
    pub(super) triangles: Cow<'a, [[u32; 3]]>,
    pub(super) face_to_plane: Vec<u32>,
    pub(super) plane_normals: Vec<[f32; 3]>,
    pub(super) facet_data: Vec<u32>,
    pub(super) facet_offsets: Vec<u32>,
    pub(super) border_points: Vec<Vec3>,
    pub(super) border_offsets: Vec<u32>,
    pub(super) plane_border_offsets: Vec<u32>,
    pub(super) surface_features: Vec<Option<Box<[SurfaceFeature]>>>,
}

impl<'a> Measuring<'a> {
    pub fn new(vertices: &'a [Point3d], triangles: &'a [[u32; 3]]) -> Self {
        Self::from_parts(Cow::Borrowed(vertices), Cow::Borrowed(triangles))
    }

    fn from_parts(vertices: Cow<'a, [Point3d]>, triangles: Cow<'a, [[u32; 3]]>) -> Self {
        let num_facets = triangles.len();
        let mut face_to_plane = vec![UNVISITED; num_facets];
        let normals: Vec<[f32; 3]> = triangles
            .iter()
            .map(|&tri| {
                let a = vertex_f32(&vertices, tri[0]);
                let b = vertex_f32(&vertices, tri[1]);
                let c = vertex_f32(&vertices, tri[2]);
                crate::geometry::mesh_normals::face_normal(a, b, c)
            })
            .collect();
        let neighbors = topology::build_face_neighbors(vertices.len(), &triangles);
        let mut plane_normals: Vec<[f32; 3]> = Vec::with_capacity(num_facets / 5);
        let mut facet_data: Vec<u32> = Vec::with_capacity(num_facets);
        let mut facet_offsets: Vec<u32> = Vec::with_capacity(num_facets / 5 + 1);
        facet_offsets.push(0);
        let mut queue: Vec<u32> = Vec::with_capacity(num_facets.min(1024));
        let mut seed = 0_usize;
        while let Some(seed_facet) = next_unvisited(&face_to_plane, seed, num_facets) {
            seed = seed_facet + 1;
            let plane_index = plane_normals.len() as u32;
            let seed_normal = normals[seed_facet];
            plane_normals.push(seed_normal);
            queue.push(seed_facet as u32);
            face_to_plane[seed_facet] = plane_index;
            drain_plane(
                (seed_normal, plane_index),
                (&normals, &neighbors),
                &mut face_to_plane,
                &mut facet_data,
                &mut queue,
            );
            let start = facet_offsets[plane_index as usize] as usize;
            facet_data[start..].sort_unstable();
            facet_offsets.push(facet_data.len() as u32);
        }

        let border_halfedges: usize = face_to_plane
            .iter()
            .enumerate()
            .map(|(facet, &plane)| {
                neighbors[facet]
                    .iter()
                    .filter(|&&neighbor| {
                        neighbor == topology::NO_NEIGHBOR
                            || face_to_plane[neighbor as usize] != plane
                    })
                    .count()
            })
            .sum();
        let topo = Topology {
            vertices: &vertices,
            triangles: &triangles,
            neighbors,
        };
        let num_planes = plane_normals.len();
        let mut border_points: Vec<Vec3> = Vec::with_capacity(border_halfedges + 64);
        let mut border_offsets: Vec<u32> = Vec::with_capacity(border_halfedges / 3 + 1);
        border_offsets.push(0);
        let mut plane_border_offsets: Vec<u32> = Vec::with_capacity(num_planes + 1);
        plane_border_offsets.push(0);
        let mut visited: Vec<[bool; 3]> = Vec::new();
        for index in 0..num_planes {
            let range = facet_offsets[index] as usize..facet_offsets[index + 1] as usize;
            topology::plane_borders(
                (&topo, &facet_data[range], &face_to_plane, index as u32),
                &mut visited,
                (&mut border_points, &mut border_offsets),
            );
            plane_border_offsets.push((border_offsets.len() - 1) as u32);
        }
        plane_normals.shrink_to_fit();
        facet_data.shrink_to_fit();
        facet_offsets.shrink_to_fit();
        border_offsets.shrink_to_fit();
        let surface_features = (0..num_planes).map(|_| None).collect();
        Self {
            vertices,
            triangles,
            face_to_plane,
            plane_normals,
            facet_data,
            facet_offsets,
            border_points,
            border_offsets,
            plane_border_offsets,
            surface_features,
        }
    }

    pub fn new_owned(vertices: Vec<Point3d>, triangles: Vec<[u32; 3]>) -> Measuring<'static> {
        Measuring::from_parts(Cow::Owned(vertices), Cow::Owned(triangles))
    }

    pub fn vertices(&self) -> &[Point3d] {
        &self.vertices
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    pub fn get_num_of_planes(&self) -> i32 {
        self.plane_normals.len() as i32
    }

    pub fn get_plane_triangle_indices(&self, idx: usize) -> &[u32] {
        let start = self.facet_offsets[idx] as usize;
        let end = self.facet_offsets[idx + 1] as usize;
        &self.facet_data[start..end]
    }

    pub fn get_plane_features(&mut self, plane_id: usize) -> &[SurfaceFeature] {
        features::ensure_features(self, plane_id);
        self.surface_features[plane_id].as_deref().unwrap()
    }

    pub fn get_feature(
        &mut self,
        face_idx: usize,
        point: Vec3,
        world_tran: Transform3d,
        only_select_plane: bool,
    ) -> Option<SurfaceFeature> {
        features::get_feature(self, face_idx, point, world_tran, only_select_plane)
    }

    pub(super) fn plane_normal(&self, idx: usize) -> Vec3 {
        let n = self.plane_normals[idx];
        Vec3::new(n[0] as f64, n[1] as f64, n[2] as f64)
    }

    pub(crate) fn plane_borders(&self, idx: usize) -> Vec<&[Vec3]> {
        let start = self.plane_border_offsets[idx] as usize;
        let end = self.plane_border_offsets[idx + 1] as usize;
        (start..end)
            .map(|b| {
                let bos = self.border_offsets[b] as usize..self.border_offsets[b + 1] as usize;
                &self.border_points[bos]
            })
            .collect()
    }
}

fn vertex_f32(vertices: &[Point3d], index: u32) -> [f32; 3] {
    let p = vertices[index as usize];
    [p.x as f32, p.y as f32, p.z as f32]
}

fn same_normal(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).abs() < 0.001 && (a[1] - b[1]).abs() < 0.001 && (a[2] - b[2]).abs() < 0.001
}

fn next_unvisited(face_to_plane: &[u32], mut seed: usize, num_facets: usize) -> Option<usize> {
    while seed < num_facets {
        if face_to_plane[seed] == UNVISITED {
            return Some(seed);
        }
        seed += 1;
    }
    None
}

fn enqueue_neighbors(
    facet: usize,
    neighbors: &[[u32; 3]],
    face_to_plane: &[u32],
    queue: &mut Vec<u32>,
) {
    for &nb in &neighbors[facet] {
        if nb != topology::NO_NEIGHBOR && face_to_plane[nb as usize] == UNVISITED {
            queue.push(nb);
        }
    }
}

fn drain_plane(
    (seed_normal, plane_index): ([f32; 3], u32),
    (normals, neighbors): (&[[f32; 3]], &[[u32; 3]]),
    face_to_plane: &mut [u32],
    facet_data: &mut Vec<u32>,
    queue: &mut Vec<u32>,
) {
    while let Some(facet) = queue.pop() {
        let facet = facet as usize;
        if !same_normal(normals[facet], seed_normal) {
            continue;
        }
        face_to_plane[facet] = plane_index;
        facet_data.push(facet as u32);
        enqueue_neighbors(facet, neighbors, face_to_plane, queue);
    }
}
