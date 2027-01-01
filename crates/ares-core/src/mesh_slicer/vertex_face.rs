//! Flat vertex-face incidence and opposite-direction face neighbours ported from
//! `VertexFaceIndex` / `create_face_neighbors_index` (`TriangleMesh.cpp:1590-1623`,
//! `MeshSplitImpl.hpp:203-272`).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
struct EdgeHasher(u64);

impl Hasher for EdgeHasher {
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type PendingQueues = HashMap<u64, (u32, u32), BuildHasherDefault<EdgeHasher>>;

fn edge_key(source: u32, target: u32) -> u64 {
    (u64::from(source) << 32) | u64::from(target)
}

fn take_pending(pending: &mut PendingQueues, next: &[u32], key: u64) -> Option<u32> {
    let Entry::Occupied(mut entry) = pending.entry(key) else {
        return None;
    };
    let (head, tail) = *entry.get();
    if head == tail {
        entry.remove();
    } else {
        entry.get_mut().0 = next[head as usize];
    }
    Some(head)
}

/// Opposite-direction face neighbours per edge slot in `(v0,v1),(v1,v2),(v2,v0)`
/// order; `-1` is an open or ambiguous edge. Each pair is assigned once, to the
/// lower face index, in the order `create_face_neighbors_index` scans candidates.
pub(crate) fn opposite_face_neighbors(triangles: &[[u32; 3]]) -> Vec<[i32; 3]> {
    if triangles.is_empty() {
        return Vec::new();
    }
    let mut neighbors = vec![[-1i32; 3]; triangles.len()];
    let mut next = vec![u32::MAX; triangles.len() * 3];
    let mut pending: PendingQueues = HashMap::with_hasher(BuildHasherDefault::default());
    pending.reserve(triangles.len().min(1_000_000));
    for (face, triangle) in triangles.iter().enumerate() {
        // A slot is a candidate partner only at the first occurrence of its source
        // vertex (`position(|&v| v == second)` in the original scan).
        let first = [
            true,
            triangle[1] != triangle[0],
            triangle[2] != triangle[0] && triangle[2] != triangle[1],
        ];
        // Pair candidates with the oldest pending opposite edge from an earlier face.
        for edge_index in 0..3 {
            if !first[edge_index] {
                continue;
            }
            let source = triangle[edge_index];
            let target = triangle[(edge_index + 1) % 3];
            let reverse = edge_key(target, source);
            let head = take_pending(&mut pending, &next, reverse);
            if let Some(slot) = head {
                let peer_face = (slot / 3) as usize;
                let peer_edge = (slot % 3) as usize;
                neighbors[face][edge_index] = peer_face as i32;
                neighbors[peer_face][peer_edge] = face as i32;
            }
        }
        // Every unpaired slot from this face becomes a pending first edge for a later face.
        for edge_index in 0..3 {
            if neighbors[face][edge_index] >= 0 {
                continue;
            }
            let source = triangle[edge_index];
            let target = triangle[(edge_index + 1) % 3];
            let slot = (face * 3 + edge_index) as u32;
            match pending.entry(edge_key(source, target)) {
                Entry::Occupied(mut entry) => {
                    let tail = entry.get().1;
                    next[tail as usize] = slot;
                    entry.get_mut().1 = slot;
                }
                Entry::Vacant(entry) => {
                    entry.insert((slot, slot));
                }
            }
        }
    }
    neighbors
}

/// `its_is_splittable` (`MeshSplitImpl.hpp:203-215`): some face is not reachable
/// from face 0 across opposite-direction shared edges.
pub(crate) fn has_second_patch_from_neighbors(neighbors: &[[i32; 3]]) -> bool {
    if neighbors.len() <= 1 {
        return false;
    }
    let mut visited = vec![false; neighbors.len()];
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

pub(crate) fn has_second_patch(triangles: &[[u32; 3]]) -> bool {
    if triangles.len() <= 1 {
        return false;
    }
    let neighbors = opposite_face_neighbors(triangles);
    has_second_patch_from_neighbors(&neighbors)
}

pub(crate) fn open_edges_from_neighbors(neighbors: &[[i32; 3]]) -> usize {
    neighbors
        .iter()
        .flat_map(|slots| slots.iter())
        .filter(|slot| **slot < 0)
        .count()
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
            for &vertex in triangles.iter().flatten() {
                start[vertex as usize + 1] += 1;
            }
            for index in 2..start.len() {
                start[index] += start[index - 1];
            }
            let mut faces = vec![0usize; start[vertex_count]];
            for (face, vertex) in triangles
                .iter()
                .enumerate()
                .flat_map(|(face, triangle)| triangle.iter().map(move |&vertex| (face, vertex)))
            {
                let slot = &mut start[vertex as usize];
                faces[*slot] = face;
                *slot += 1;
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
            reference_face(&index, &mut neighbors, face, *triangle);
        }
        neighbors
    }

    fn reference_face(
        index: &RefVertexFaceIndex<'_>,
        neighbors: &mut [[i32; 3]],
        face: usize,
        triangle: [u32; 3],
    ) {
        for edge_index in 0..3 {
            if neighbors[face][edge_index] < 0 {
                reference_pair_edge(index, neighbors, face, triangle, edge_index);
            }
        }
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
            let actual = opposite_face_neighbors(&triangles);
            assert_eq!(actual, expected, "random mesh case {case}: {triangles:?}");
        }
    }

    fn cylinder_triangles(segments: usize, shuffled: bool) -> Vec<[u32; 3]> {
        let mut triangles = Vec::with_capacity(4 * segments);
        let top_center = (2 * segments) as u32;
        let bottom_center = top_center + 1;
        let mut push_segment = |index: usize| {
            let next = (index + 1) % segments;
            let (top, top_next) = (index as u32, next as u32);
            let (bottom, bottom_next) = ((segments + index) as u32, (segments + next) as u32);
            triangles.push([top_center, top, top_next]);
            triangles.push([bottom_center, bottom_next, bottom]);
            triangles.push([top, bottom, top_next]);
            triangles.push([top_next, bottom, bottom_next]);
        };
        if shuffled {
            for index in (0..segments).step_by(2) {
                push_segment(index);
            }
            for index in (1..segments).step_by(2) {
                push_segment(index);
            }
        } else {
            for index in 0..segments {
                push_segment(index);
            }
        }
        triangles
    }

    fn assert_cylinder_fast(shuffled: bool) {
        const SEGMENTS: usize = 250_000;
        let triangles = cylinder_triangles(SEGMENTS, shuffled);
        let start = Instant::now();
        let neighbors = opposite_face_neighbors(&triangles);
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(10),
            "opposite_face_neighbors took {elapsed:?} (shuffled={shuffled})"
        );
        assert_eq!(neighbors.len(), triangles.len());
        assert!(neighbors.iter().flatten().all(|&neighbor| neighbor >= 0));
    }

    #[test]
    fn cylinder_with_valence_250000_finishes_under_ten_seconds() {
        assert_cylinder_fast(false);
    }

    #[test]
    fn cylinder_with_shuffled_faces_finishes_under_ten_seconds() {
        assert_cylinder_fast(true);
    }
}
