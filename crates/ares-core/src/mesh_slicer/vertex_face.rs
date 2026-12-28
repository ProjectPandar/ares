//! Flat vertex-face incidence and opposite-direction face neighbours ported from
//! `VertexFaceIndex` / `create_face_neighbors_index` (`TriangleMesh.cpp:1590-1623`,
//! `MeshSplitImpl.hpp:203-272`).

struct VertexFaceIndex<'a> {
    start: Vec<usize>,
    faces: Vec<usize>,
    triangles: &'a [[u32; 3]],
}

impl<'a> VertexFaceIndex<'a> {
    fn new(vertex_count: usize, triangles: &'a [[u32; 3]]) -> Self {
        let mut start = vec![0usize; vertex_count + 1];
        for triangle in triangles {
            for &vertex in triangle {
                start[vertex as usize + 1] += 1;
            }
        }
        for index in 2..start.len() {
            start[index] += start[index - 1];
        }
        let mut faces = vec![0usize; start[vertex_count]];
        for (face, triangle) in triangles.iter().enumerate() {
            for &vertex in triangle {
                let slot = &mut start[vertex as usize];
                faces[*slot] = face;
                *slot += 1;
            }
        }
        // The scatter left each start entry at the next vertex's offset; revert it
        // the way VertexFaceIndex::create does (`TriangleMesh.cpp:1605-1612`).
        for index in (1..start.len()).rev() {
            start[index] = start[index - 1];
        }
        start[0] = 0;
        Self {
            start,
            faces,
            triangles,
        }
    }

    fn faces(&self, vertex: u32) -> &[usize] {
        let vertex = vertex as usize;
        &self.faces[self.start[vertex]..self.start[vertex + 1]]
    }
}

/// Opposite-direction face neighbours per edge slot in `(v0,v1),(v1,v2),(v2,v0)`
/// order; `-1` is an open or ambiguous edge. Each pair is assigned once, to the
/// lower face index, in the order `create_face_neighbors_index` scans candidates.
pub(crate) fn opposite_face_neighbors(
    triangles: &[[u32; 3]],
    vertex_count: usize,
) -> Vec<[i32; 3]> {
    if triangles.is_empty() {
        return Vec::new();
    }
    let index = VertexFaceIndex::new(vertex_count, triangles);
    let mut neighbors = vec![[-1i32; 3]; triangles.len()];
    for (face, triangle) in triangles.iter().enumerate() {
        for edge_index in 0..3 {
            if neighbors[face][edge_index] < 0 {
                pair_edge(&index, &mut neighbors, face, *triangle, edge_index);
            }
        }
    }
    neighbors
}

fn pair_edge(
    index: &VertexFaceIndex<'_>,
    neighbors: &mut [[i32; 3]],
    face: usize,
    triangle: [u32; 3],
    edge_index: usize,
) {
    let first = triangle[edge_index];
    let second = triangle[(edge_index + 1) % 3];
    for &other in index.faces(first).iter().filter(|&&other| other > face) {
        let other_triangle = index.triangles[other];
        let Some(vertex_index) = other_triangle.iter().position(|&v| v == second) else {
            continue;
        };
        if first != other_triangle[(vertex_index + 1) % 3] || neighbors[other][vertex_index] >= 0 {
            continue;
        }
        neighbors[face][edge_index] = other as i32;
        neighbors[other][vertex_index] = face as i32;
        break;
    }
}

/// `its_is_splittable` (`MeshSplitImpl.hpp:203-215`): some face is not reachable
/// from face 0 across opposite-direction shared edges.
pub(crate) fn has_second_patch(triangles: &[[u32; 3]], vertex_count: usize) -> bool {
    if triangles.len() <= 1 {
        return false;
    }
    let neighbors = opposite_face_neighbors(triangles, vertex_count);
    let mut visited = vec![false; triangles.len()];
    let mut stack = vec![0usize];
    visited[0] = true;
    while let Some(face) = stack.pop() {
        for neighbor in neighbors[face]
            .into_iter()
            .filter(|&neighbor| neighbor >= 0)
        {
            let neighbor = neighbor as usize;
            if visited[neighbor] {
                continue;
            }
            visited[neighbor] = true;
            stack.push(neighbor);
        }
    }
    visited.contains(&false)
}
