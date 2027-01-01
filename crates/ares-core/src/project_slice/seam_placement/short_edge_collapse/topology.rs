//! Mesh adjacency and vertex-normal inputs to `its_short_edge_collpase`.

use super::IndexedMesh;
use crate::project_slice::seam_placement::mesh::Vec3;

#[cfg(all(
    feature = "parallel",
    any(not(target_arch = "wasm32"), feature = "wasm-threads")
))]
const PARALLEL_FACE_THRESHOLD: usize = 16_384;
const PACKED_ORIGIN_LIMIT: usize = 1 << 30;
const NO_NEIGHBOR: i32 = -1;

#[derive(Clone, Copy)]
struct DirectedEdgeUse {
    origin_slot: u32,
    face: u32,
}

/// `create_face_neighbors_index` sequential semantics
/// (MeshSplitImpl.hpp:224-295): for each unassigned edge, the first later
/// face sharing the oppositely-oriented edge wins.
pub(super) fn face_neighbors(mesh: &IndexedMesh) -> Vec<[i32; 3]> {
    if mesh.vertices.len() >= PACKED_ORIGIN_LIMIT || mesh.indices.len() > u32::MAX as usize {
        return face_neighbors_unpacked(mesh);
    }
    let vertex_count = mesh.vertices.len();
    let mut offsets = vec![0_u32; vertex_count + 1];
    for face in &mesh.indices {
        for slot in 0..3 {
            let origin = face[slot];
            if face[..slot].contains(&origin) {
                continue;
            }
            let target = face[(slot + 1) % 3];
            offsets[target as usize + 1] += 1;
        }
    }
    for i in 1..=vertex_count {
        offsets[i] += offsets[i - 1];
    }
    let mut write_pos = offsets[..vertex_count].to_vec();
    let mut uses = vec![
        DirectedEdgeUse {
            origin_slot: 0,
            face: 0,
        };
        offsets[vertex_count] as usize
    ];
    for (face_idx, face) in mesh.indices.iter().enumerate() {
        for slot in 0..3 {
            let origin = face[slot];
            if face[..slot].contains(&origin) {
                continue;
            }
            let target = face[(slot + 1) % 3] as usize;
            let pos = write_pos[target] as usize;
            uses[pos] = DirectedEdgeUse {
                origin_slot: (origin << 2) | slot as u32,
                face: face_idx as u32,
            };
            write_pos[target] += 1;
        }
    }
    let mut neighbors = vec![[NO_NEIGHBOR; 3]; mesh.indices.len()];
    {
        let mut search = DirectedNeighborSearch {
            offsets: &offsets,
            uses: &uses,
            neighbors: &mut neighbors,
        };
        for face_idx in 0..mesh.indices.len() {
            let face = mesh.indices[face_idx];
            for edge_index in 0..3 {
                search.assign(face_idx, face, edge_index);
            }
        }
    }
    neighbors
}

struct DirectedNeighborSearch<'a> {
    offsets: &'a [u32],
    uses: &'a [DirectedEdgeUse],
    neighbors: &'a mut Vec<[i32; 3]>,
}

impl DirectedNeighborSearch<'_> {
    fn assign(&mut self, face_idx: usize, face: [u32; 3], edge_index: usize) {
        if self.neighbors[face_idx][edge_index] != NO_NEIGHBOR {
            return;
        }
        let edge_first = face[edge_index];
        let edge_second = face[(edge_index + 1) % 3];
        let start = self.offsets[edge_first as usize] as usize;
        let end = self.offsets[edge_first as usize + 1] as usize;
        for &entry in &self.uses[start..end] {
            let other_face = entry.face as usize;
            if other_face <= face_idx {
                continue;
            }
            if entry.origin_slot >> 2 != edge_second {
                continue;
            }
            let vertex_index = (entry.origin_slot & 3) as usize;
            if self.neighbors[other_face][vertex_index] != NO_NEIGHBOR {
                continue;
            }
            self.neighbors[face_idx][edge_index] = other_face as i32;
            self.neighbors[other_face][vertex_index] = face_idx as i32;
            break;
        }
    }
}

fn face_neighbors_unpacked(mesh: &IndexedMesh) -> Vec<[i32; 3]> {
    let vertex_count = mesh.vertices.len();
    let mut offsets = vec![0_u32; vertex_count + 1];
    for face in &mesh.indices {
        for &corner in face {
            offsets[corner as usize + 1] += 1;
        }
    }
    for i in 1..=vertex_count {
        offsets[i] += offsets[i - 1];
    }
    let mut write_pos = offsets[..vertex_count].to_vec();
    let mut flat_faces = vec![0_u32; offsets[vertex_count] as usize];
    for (face_idx, face) in mesh.indices.iter().enumerate() {
        for &corner in face {
            let pos = write_pos[corner as usize] as usize;
            flat_faces[pos] = face_idx as u32;
            write_pos[corner as usize] += 1;
        }
    }
    let mut neighbors = vec![[NO_NEIGHBOR; 3]; mesh.indices.len()];
    {
        let mut search = EdgeNeighborSearch {
            mesh,
            offsets: &offsets,
            flat_faces: &flat_faces,
            neighbors: &mut neighbors,
        };
        for face_idx in 0..mesh.indices.len() {
            let triangle_indices = mesh.indices[face_idx];
            for edge_index in 0..3 {
                search.assign(face_idx, triangle_indices, edge_index);
            }
        }
    }
    neighbors
}

/// `its_triangle_edge` + the oppositely-oriented shared-edge search
/// (MeshSplitImpl.hpp:248-271): the first later face containing the second
/// edge vertex, oriented backwards, claims the edge.
struct EdgeNeighborSearch<'a> {
    mesh: &'a IndexedMesh,
    offsets: &'a [u32],
    flat_faces: &'a [u32],
    neighbors: &'a mut Vec<[i32; 3]>,
}

impl EdgeNeighborSearch<'_> {
    fn assign(&mut self, face_idx: usize, triangle_indices: [u32; 3], edge_index: usize) {
        if self.neighbors[face_idx][edge_index] != NO_NEIGHBOR {
            // This edge already has a neighbor assigned
            // (MeshSplitImpl.hpp:244-247).
            return;
        }
        let edge_first = triangle_indices[edge_index];
        let edge_second = triangle_indices[(edge_index + 1) % 3];
        let start = self.offsets[edge_first as usize] as usize;
        let end = self.offsets[edge_first as usize + 1] as usize;
        for &other_face in &self.flat_faces[start..end] {
            if other_face as usize <= face_idx {
                continue;
            }
            let face_indices = self.mesh.indices[other_face as usize];
            let Some(vertex_index) = its_triangle_vertex_index(face_indices, edge_second) else {
                continue;
            };
            if edge_first != face_indices[(vertex_index + 1) % 3] {
                continue;
            }
            if self.neighbors[other_face as usize][vertex_index] != NO_NEIGHBOR {
                continue;
            }
            self.neighbors[face_idx][edge_index] = other_face as i32;
            self.neighbors[other_face as usize][vertex_index] = face_idx as i32;
            break;
        }
    }
}

/// `its_triangle_vertex_index` (TriangleMesh.hpp:247-252).
#[inline]
fn its_triangle_vertex_index(face: [u32; 3], vertex_idx: u32) -> Option<usize> {
    if face[0] == vertex_idx {
        Some(0)
    } else if face[1] == vertex_idx {
        Some(1)
    } else if face[2] == vertex_idx {
        Some(2)
    } else {
        None
    }
}

#[inline]
fn nelson_face_term(vertices: &[Vec3], face: [u32; 3]) -> (Vec3, [f32; 3]) {
    let [a, b, c] = [
        vertices[face[0] as usize],
        vertices[face[1] as usize],
        vertices[face[2] as usize],
    ];
    let normal = (b - a).cross(c - a).normalized();
    let e0 = (a - b).norm();
    let e1 = (b - c).norm();
    let e2 = (c - a).norm();
    (normal, [e0 * e2, e0 * e1, e1 * e2])
}

/// `NormalUtils::create_normals_nelson_weighted` (NormalUtils.cpp:96-127;
/// the default `VertexNormalType` at NormalUtils.hpp:51).
pub(super) fn nelson_max_normals(mesh: &IndexedMesh) -> Vec<Vec3> {
    let mut normals = vec![Vec3::new(0.0, 0.0, 0.0); mesh.vertices.len()];
    let mut count = vec![0.0_f32; mesh.vertices.len()];
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if mesh.indices.len() >= PARALLEL_FACE_THRESHOLD && rayon::current_num_threads() > 1 {
        use rayon::prelude::*;
        let face_terms: Vec<(Vec3, [f32; 3])> = mesh
            .indices
            .par_iter()
            .map(|&face| nelson_face_term(&mesh.vertices, face))
            .collect();
        for (face, (normal, coefficients)) in mesh.indices.iter().zip(face_terms) {
            for (&corner, weight) in face.iter().zip(coefficients) {
                let corner = corner as usize;
                normals[corner] += normal * weight;
                count[corner] += weight;
            }
        }
        for (normal, weight) in normals.iter_mut().zip(count) {
            *normal = *normal / weight;
        }
        return normals;
    }
    for &face in &mesh.indices {
        let (normal, coefficients) = nelson_face_term(&mesh.vertices, face);
        for (&corner, weight) in face.iter().zip(coefficients) {
            let corner = corner as usize;
            normals[corner] += normal * weight;
            count[corner] += weight;
        }
    }
    for (normal, weight) in normals.iter_mut().zip(count) {
        *normal = *normal / weight;
    }
    normals
}
