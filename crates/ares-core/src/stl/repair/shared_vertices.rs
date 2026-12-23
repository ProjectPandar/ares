use super::{Facet, Neighbors, OPEN_EDGE, connectivity, coordinates};
use crate::Triangle;

// admesh/shared.cpp:35-108 stl_generate_shared_vertices using the repair links.
pub(super) fn index_linked(
    facets: &[Facet],
    neighbors: &[Neighbors],
) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    index_with(neighbors, |facet, corner| {
        coordinates(facets[facet].vertices[corner])
    })
}

// Non-linked fallback for plain mesh loaders that only hold a triangle soup.
pub(crate) fn index_vertices(facets: &[Triangle]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let neighbors = connectivity::fan_neighbors(facets);
    index_with(&neighbors, |facet, corner| {
        coordinates(facets[facet].vertices()[corner])
    })
}

fn index_with(
    neighbors: &[Neighbors],
    point: impl Fn(usize, usize) -> [f32; 3],
) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut vertices = Vec::with_capacity(neighbors.len() / 2);
    let mut indices = vec![[u32::MAX; 3]; neighbors.len()];
    let mut visited = vec![usize::MAX; neighbors.len()];
    for facet in 0..neighbors.len() {
        for corner in 0..3 {
            if indices[facet][corner] == u32::MAX {
                let id = vertices.len();
                vertices.push(point(facet, corner));
                index_fan(
                    neighbors,
                    &mut indices,
                    &mut visited,
                    (facet, corner),
                    id as u32,
                );
            }
        }
    }
    (vertices, indices)
}

// vnot is the corner opposite the incoming edge; adding three encodes equally
// oriented edges.
fn index_fan(
    neighbors: &[Neighbors],
    indices: &mut [[u32; 3]],
    visited: &mut [usize],
    (seed, corner): (usize, usize),
    id: u32,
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
        indices[facet][pivot] = id;
        visited[facet] = id as usize;
        let next = neighbors[facet].facet[edge];
        if next == OPEN_EDGE {
            if reversed {
                break;
            }
            backwards = true;
            reversed = true;
            vnot = (corner + 1) % 3;
            facet = seed;
        } else {
            if next >= neighbors.len() || visited[next] == id as usize {
                break;
            }
            vnot = neighbors[facet].vnot[edge];
            facet = next;
        }
    }
}
