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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    struct RefVertexFaceIndex<'a> {
        start: Vec<usize>,
        faces: Vec<usize>,
        triangles: &'a [[u32; 3]],
    }

    impl<'a> RefVertexFaceIndex<'a> {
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

    fn reference_opposite_face_neighbors(
        triangles: &[[u32; 3]],
        vertex_count: usize,
    ) -> Vec<[i32; 3]> {
        if triangles.is_empty() {
            return Vec::new();
        }
        let index = RefVertexFaceIndex::new(vertex_count, triangles);
        let mut neighbors = vec![[-1i32; 3]; triangles.len()];
        for (face, triangle) in triangles.iter().enumerate() {
            for edge_index in 0..3 {
                if neighbors[face][edge_index] < 0 {
                    reference_pair_edge(&index, &mut neighbors, face, *triangle, edge_index);
                }
            }
        }
        neighbors
    }

    fn reference_pair_edge(
        index: &RefVertexFaceIndex<'_>,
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
            if first != other_triangle[(vertex_index + 1) % 3]
                || neighbors[other][vertex_index] >= 0
            {
                continue;
            }
            neighbors[face][edge_index] = other as i32;
            neighbors[other][vertex_index] = face as i32;
            break;
        }
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 as u32
        }
    }

    #[test]
    fn matches_reference_on_random_non_manifold_meshes() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for case in 0..200 {
            let vertex_count = 1 + (rng.next() as usize % 12);
            let triangle_count = 1 + (rng.next() as usize % 18);
            let random_triangle = |rng: &mut Rng| {
                [
                    rng.next() % vertex_count as u32,
                    rng.next() % vertex_count as u32,
                    rng.next() % vertex_count as u32,
                ]
            };
            let mut triangles: Vec<[u32; 3]> = (0..triangle_count)
                .map(|_| random_triangle(&mut rng))
                .collect();
            if case % 2 == 0 {
                let copy = triangles[rng.next() as usize % triangles.len()];
                triangles.push(copy);
            }
            if case % 3 == 0 {
                let index = rng.next() as usize % triangles.len();
                triangles[index].swap(1, 2);
            }
            if case % 5 == 0 && triangles.len() > 1 {
                let mut reversed = triangles[0];
                reversed.reverse();
                triangles.push(reversed);
            }
            let expected = reference_opposite_face_neighbors(&triangles, vertex_count);
            let actual = opposite_face_neighbors(&triangles, vertex_count);
            assert_eq!(actual, expected, "random mesh case {case}: {triangles:?}");
        }
    }

    #[test]
    fn cylinder_with_valence_250000_finishes_under_one_second() {
        const SEGMENTS: usize = 250_000;
        let mut triangles = Vec::with_capacity(4 * SEGMENTS);
        let top_center = (2 * SEGMENTS) as u32;
        let bottom_center = top_center + 1;
        for index in 0..SEGMENTS {
            let next = (index + 1) % SEGMENTS;
            let (top, top_next) = (index as u32, next as u32);
            let (bottom, bottom_next) = ((SEGMENTS + index) as u32, (SEGMENTS + next) as u32);
            triangles.push([top_center, top, top_next]);
            triangles.push([bottom_center, bottom_next, bottom]);
            triangles.push([top, bottom, top_next]);
            triangles.push([top_next, bottom, bottom_next]);
        }
        let start = Instant::now();
        let neighbors = opposite_face_neighbors(&triangles, 2 * SEGMENTS + 2);
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(1),
            "opposite_face_neighbors took {elapsed:?}"
        );
        assert_eq!(neighbors.len(), triangles.len());
        assert!(neighbors.iter().flatten().all(|&neighbor| neighbor >= 0));
    }
}
