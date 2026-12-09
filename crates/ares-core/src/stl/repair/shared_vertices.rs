use super::{Neighbors, OPEN_EDGE, connectivity};
use crate::Triangle;

pub(crate) fn index_vertices(facets: &[Triangle]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let neighbors = connectivity::fan_neighbors(facets);
    let mut vertices = Vec::with_capacity(facets.len() / 2);
    let mut indices = vec![[u32::MAX; 3]; facets.len()];
    let mut visited = vec![usize::MAX; facets.len()];
    for (facet, triangle) in facets.iter().enumerate() {
        for (corner, point) in triangle.vertices().iter().enumerate() {
            if indices[facet][corner] == u32::MAX {
                let id = vertices.len();
                vertices.push([point.x, point.y, point.z]);
                index_fan(&neighbors, &mut indices, &mut visited, (facet, corner), id);
            }
        }
    }
    (vertices, indices)
}

// ADMesh shared.cpp::stl_generate_shared_vertices. vnot is the corner opposite
// the incoming edge; adding three encodes equally oriented edges.
fn index_fan(
    neighbors: &[Neighbors],
    indices: &mut [[u32; 3]],
    visited: &mut [usize],
    (seed, corner): (usize, usize),
    id: usize,
) {
    let mut facet = seed;
    let mut vnot = (corner + 2) % 3;
    let mut backwards = false;
    let mut reversed = false;
    loop {
        let flipped = vnot >= 3;
        let pivot = (vnot + if flipped == backwards { 1 } else { 2 }) % 3;
        backwards ^= flipped;
        let edge = if backwards { pivot } else { vnot % 3 };
        indices[facet][pivot] = id as u32;
        visited[facet] = id;
        let next = neighbors[facet].facet[edge];
        if next == OPEN_EDGE {
            if reversed {
                break;
            }
            // Restart at the seed and traverse toward the other open edge.
            backwards = true;
            reversed = true;
            vnot = (corner + 1) % 3;
            facet = seed;
        } else {
            if next >= neighbors.len() || visited[next] == id {
                break;
            }
            vnot = neighbors[facet].vnot[edge];
            facet = next;
        }
    }
}
