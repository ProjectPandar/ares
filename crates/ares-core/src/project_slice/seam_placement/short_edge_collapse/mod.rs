//! `ShortEdgeCollapse.cpp:11-187` `its_short_edge_collpase` — deterministic
//! mesh decimation used by `SeamPlacer.cpp:650-653` on the occlusion mesh
//! before visibility sampling.

mod shuffle;
mod topology;

use super::mesh::Vec3;
use shuffle::ShuffleRng;
use topology::{face_neighbors, nelson_max_normals};

/// Indexed occlusion mesh: `its_merge` concatenation of per-volume meshes
/// (SeamPlacer.cpp:640-647).
pub(super) struct IndexedMesh {
    pub(super) vertices: Vec<Vec3>,
    pub(super) indices: Vec<[u32; 3]>,
}

/// `ShortEdgeCollapse.cpp:11-187`.
pub(super) fn short_edge_collapse(mesh: &mut IndexedMesh, target_triangle_count: usize) {
    assert!(
        mesh.indices.len() <= i32::MAX as usize && mesh.vertices.len() < u32::MAX as usize,
        "short_edge_collapse requires <= i32::MAX faces and < u32::MAX vertices"
    );
    let (triangles_neighbors, min_vertex_dot_product) = decimation_inputs(mesh);
    let mut state = CollapseState {
        vertices_index_mapping: (0..mesh.vertices.len() as u32).collect(),
        flatten_queue: Vec::new(),
        triangles_neighbors,
        face_removal_flags: vec![false; mesh.indices.len()],
        min_vertex_dot_product,
    };
    let mut face_indices: Vec<u32> = (0..mesh.indices.len() as u32).collect();
    let mut tmp_face_indices = Vec::with_capacity(mesh.indices.len());
    let mut decimation_ratio = 1.0_f32;
    let mut edge_len = 0.2_f32;
    let mut generator = ShuffleRng::new(27_644_437);

    while face_indices.len() > target_triangle_count {
        // `ShortEdgeCollapse.cpp:99`: the unsuffixed `1.0` promotes the
        // factor and product to double before narrowing to float.
        edge_len = (f64::from(edge_len) * (2.0 - f64::from(decimation_ratio))) as f32;
        let query = CollapseQuery {
            mesh,
            max_edge_len_squared: edge_len * edge_len,
        };
        generator.shuffle(&mut face_indices);

        let mut allowed_face_removals = face_indices.len() as i64 - target_triangle_count as i64;
        for &face_idx in &face_indices {
            if state.face_removal_flags[face_idx as usize] {
                continue;
            }
            if collapse_shortest_edge(&query, &mut state, face_idx as usize) {
                allowed_face_removals -= 2;
            }
            if allowed_face_removals <= 0 {
                break;
            }
        }

        let previous_size = face_indices.len();
        tmp_face_indices.clear();
        tmp_face_indices.extend(
            face_indices
                .iter()
                .copied()
                .filter(|&face_idx| !state.face_removal_flags[face_idx as usize]),
        );
        std::mem::swap(&mut face_indices, &mut tmp_face_indices);
        decimation_ratio = (previous_size - face_indices.len()) as f32 / previous_size as f32;
    }

    // ShortEdgeCollapse.cpp:171-186: extract the decimated mesh.
    let mut final_vertices_mapping = vec![u32::MAX; mesh.vertices.len()];
    let mut final_vertices = Vec::with_capacity(face_indices.len());
    let mut final_indices = Vec::with_capacity(face_indices.len());
    for idx in face_indices.iter().copied() {
        let raw_face = mesh.indices[idx as usize];
        let mut final_face = [
            state.final_index(raw_face[0]),
            state.final_index(raw_face[1]),
            state.final_index(raw_face[2]),
        ];
        if final_face[0] == final_face[1]
            || final_face[1] == final_face[2]
            || final_face[2] == final_face[0]
        {
            continue;
        }
        for corner in &mut final_face {
            let key = *corner as usize;
            let slot = &mut final_vertices_mapping[key];
            if *slot == u32::MAX {
                *slot = final_vertices.len() as u32;
                final_vertices.push(mesh.vertices[key]);
            }
            *corner = *slot;
        }
        final_indices.push(final_face);
    }

    mesh.vertices = final_vertices;
    mesh.indices = final_indices;
}

#[inline]
fn double_normalized_face_normal(vertices: &[Vec3], face: [u32; 3]) -> Vec3 {
    let [a, b, c] = [
        vertices[face[0] as usize],
        vertices[face[1] as usize],
        vertices[face[2] as usize],
    ];
    (b - a).cross(c - b).normalized().normalized()
}

#[inline]
fn accumulate_min_dot(face: [u32; 3], normal: Vec3, vertex_normals: &[Vec3], min_dot: &mut [f32]) {
    for corner in face {
        let corner = corner as usize;
        let candidate = normal.dot(vertex_normals[corner]);
        if candidate < min_dot[corner] {
            min_dot[corner] = candidate;
        }
    }
}

fn decimation_inputs(mesh: &IndexedMesh) -> (Vec<[i32; 3]>, Vec<f32>) {
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if mesh.indices.len() >= 16_384 && rayon::current_num_threads() > 1 {
        return rayon::join(|| face_neighbors(mesh), || min_vertex_dot_products(mesh));
    }
    (face_neighbors(mesh), min_vertex_dot_products(mesh))
}

fn min_vertex_dot_products(mesh: &IndexedMesh) -> Vec<f32> {
    // ShortEdgeCollapse.cpp:41-54: min vertex dot product with
    // `NormalUtils::create_normals` (Nelson-Max weighted) and
    // `its_face_normal` face normals (TriangleMesh.hpp:329-332: the cross
    // uses (b-a, c-b) and the result is normalized twice).
    let vertex_normals = nelson_max_normals(mesh);
    let mut min_vertex_dot_product = vec![1.0_f32; mesh.vertices.len()];
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if mesh.indices.len() >= 16_384 && rayon::current_num_threads() > 1 {
        use rayon::prelude::*;
        let face_normals: Vec<Vec3> = mesh
            .indices
            .par_iter()
            .map(|&face| double_normalized_face_normal(&mesh.vertices, face))
            .collect();
        for (&face, normal) in mesh.indices.iter().zip(face_normals) {
            accumulate_min_dot(face, normal, &vertex_normals, &mut min_vertex_dot_product);
        }
        return min_vertex_dot_product;
    }
    for &face in &mesh.indices {
        let normal = double_normalized_face_normal(&mesh.vertices, face);
        accumulate_min_dot(face, normal, &vertex_normals, &mut min_vertex_dot_product);
    }
    min_vertex_dot_product
}

/// Per-iteration inputs of the collapse pass.
struct CollapseQuery<'a> {
    mesh: &'a IndexedMesh,
    max_edge_len_squared: f32,
}

/// Carry-over collapse state.
struct CollapseState {
    vertices_index_mapping: Vec<u32>,
    flatten_queue: Vec<u32>,
    triangles_neighbors: Vec<[i32; 3]>,
    face_removal_flags: Vec<bool>,
    min_vertex_dot_product: Vec<f32>,
}

impl CollapseState {
    /// ShortEdgeCollapse.cpp:17-31: resolve the merge chain with path
    /// flattening so later lookups are O(1).
    #[inline]
    fn final_index(&mut self, orig: u32) -> u32 {
        let parent = self.vertices_index_mapping[orig as usize];
        if parent == orig {
            return orig;
        }
        let grand = self.vertices_index_mapping[parent as usize];
        if grand == parent {
            return parent;
        }
        self.flatten_queue.clear();
        self.flatten_queue.push(orig);
        let mut idx = parent;
        while self.vertices_index_mapping[idx as usize] != idx {
            self.flatten_queue.push(idx);
            idx = self.vertices_index_mapping[idx as usize];
        }
        for &flattened in &self.flatten_queue {
            self.vertices_index_mapping[flattened as usize] = idx;
        }
        idx
    }

    #[inline]
    fn try_collapse_edge(
        &mut self,
        max_edge_len_squared: f32,
        face_edge: (usize, usize),
        keep: (u32, Vec3),
        remove: (u32, Vec3),
    ) -> bool {
        if (keep.1 - remove.1).norm_squared() > max_edge_len_squared {
            return false;
        }
        let (mut keep_idx, mut remove_idx) = (keep.0 as usize, remove.0 as usize);
        if self.min_vertex_dot_product[remove_idx] < self.min_vertex_dot_product[keep_idx] {
            std::mem::swap(&mut keep_idx, &mut remove_idx);
        }
        self.vertices_index_mapping[remove_idx] = self.vertices_index_mapping[keep_idx];

        let (face_idx, edge_idx) = face_edge;
        let neighbor_to_remove_face_idx = self.triangles_neighbors[face_idx][edge_idx];
        remove_face(face_idx as i32, neighbor_to_remove_face_idx, self);
        remove_face(neighbor_to_remove_face_idx, face_idx as i32, self);
        true
    }
}

/// ShortEdgeCollapse.cpp:105-145: attempt one edge collapse on the given
/// face; returns true when two faces were removed.
fn collapse_shortest_edge(
    query: &CollapseQuery<'_>,
    state: &mut CollapseState,
    face_idx: usize,
) -> bool {
    let face = query.mesh.indices[face_idx];
    let v0 = state.final_index(face[0]);
    let v1 = state.final_index(face[1]);
    let p0 = query.mesh.vertices[v0 as usize];
    let p1 = query.mesh.vertices[v1 as usize];
    if state.try_collapse_edge(
        query.max_edge_len_squared,
        (face_idx, 0),
        (v0, p0),
        (v1, p1),
    ) {
        return true;
    }
    let v2 = state.final_index(face[2]);
    let p2 = query.mesh.vertices[v2 as usize];
    if state.try_collapse_edge(
        query.max_edge_len_squared,
        (face_idx, 1),
        (v1, p1),
        (v2, p2),
    ) {
        return true;
    }
    state.try_collapse_edge(
        query.max_edge_len_squared,
        (face_idx, 2),
        (v2, p2),
        (v0, p0),
    )
}

/// ShortEdgeCollapse.cpp:63-77. Note the `> 0` guards match upstream
/// verbatim (neighbor index 0 is skipped — an upstream quirk kept
/// bug-for-bug).
fn remove_face(face_idx: i32, other_face_idx: i32, state: &mut CollapseState) {
    if face_idx < 0 {
        return;
    }
    let face_slot = face_idx as usize;
    state.face_removal_flags[face_slot] = true;
    let neighbors_of_face = state.triangles_neighbors[face_slot];
    let n_a = if neighbors_of_face[0] != other_face_idx {
        neighbors_of_face[0]
    } else {
        neighbors_of_face[1]
    };
    let n_b = if neighbors_of_face[2] != other_face_idx {
        neighbors_of_face[2]
    } else {
        neighbors_of_face[1]
    };
    if n_a > 0
        && let Some(slot) = state.triangles_neighbors[n_a as usize]
            .iter_mut()
            .position(|slot| *slot == face_idx)
    {
        state.triangles_neighbors[n_a as usize][slot] = n_b;
    }
    if n_b > 0
        && let Some(slot) = state.triangles_neighbors[n_b as usize]
            .iter_mut()
            .position(|slot| *slot == face_idx)
    {
        state.triangles_neighbors[n_b as usize][slot] = n_a;
    }
}
