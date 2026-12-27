use crate::{SliceError, geometry::fixed_gcc_sort_by};

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct MeshTopology {
    face_edge_ids: Vec<[u32; 3]>,
    edge_count: u64,
}

const CONSUMED_EDGE_USE: u32 = u32::MAX;
const EMPTY_FIRST_USE: u32 = u32::MAX;
const MAX_PACKED_FACES: usize = (1 << 29) - 1;

impl MeshTopology {
    pub(crate) fn build_face_neighbors(&self) -> Vec<[Option<usize>; 3]> {
        let mut neighbors = vec![[None; 3]; self.face_edge_ids.len()];
        let mut first_use = vec![EMPTY_FIRST_USE; self.edge_count as usize];
        for (slot, &edge) in self.face_edge_ids.iter().flatten().enumerate() {
            let (face, local) = (slot / 3, slot % 3);
            let entry = &mut first_use[edge as usize];
            let prev = *entry;
            if prev != EMPTY_FIRST_USE {
                let other_face = (prev >> 2) as usize;
                let other_local = (prev & 3) as usize;
                neighbors[face][local] = Some(other_face);
                neighbors[other_face][other_local] = Some(face);
            } else {
                *entry = ((face as u32) << 2) | (local as u32);
            }
        }
        neighbors
    }
    pub(crate) fn face_edge_ids(&self) -> &[[u32; 3]] {
        &self.face_edge_ids
    }

    pub(crate) const fn edge_count(&self) -> u64 {
        self.edge_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EdgeUse {
    low: u32,
    high: u32,
    /// `(face << 3) | (local_edge << 1) | reversed`, or `CONSUMED_EDGE_USE`.
    packed: u32,
}

impl EdgeUse {
    #[inline(always)]
    const fn new(low: u32, high: u32, face: usize, local_edge: usize, reversed: bool) -> Self {
        Self {
            low,
            high,
            packed: ((face as u32) << 3) | ((local_edge as u32) << 1) | (reversed as u32),
        }
    }

    #[inline(always)]
    const fn key_u64(self) -> u64 {
        ((self.low as u64) << 32) | (self.high as u64)
    }

    #[inline(always)]
    const fn is_consumed(self) -> bool {
        self.packed == CONSUMED_EDGE_USE
    }

    #[inline(always)]
    const fn face(self) -> usize {
        (self.packed >> 3) as usize
    }

    #[inline(always)]
    const fn local_edge(self) -> usize {
        ((self.packed >> 1) & 3) as usize
    }

    #[inline(always)]
    const fn reversed(self) -> bool {
        (self.packed & 1) != 0
    }
}

pub(crate) fn index_mesh_edges(triangles: &[[u32; 3]]) -> Result<MeshTopology, SliceError> {
    if triangles.len() >= MAX_PACKED_FACES {
        return Err(edge_range_error());
    }
    let mut uses = sorted_edge_uses(triangles);

    let mut face_edge_ids = vec![[0; 3]; triangles.len()];
    let mut group_start = 0;
    let mut edge_count = 0_u64;
    while group_start < uses.len() {
        let group_end = equal_key_group_end(&uses, group_start);
        let group = &mut uses[group_start..group_end];
        // TriangleMesh.cpp:565-613: pair opposite first, then same direction.
        for i in 0..group.len() {
            let first = group[i];
            if first.is_consumed() {
                continue;
            }
            let remaining = &group[i + 1..];
            let partner = remaining
                .iter()
                .position(|candidate| {
                    !candidate.is_consumed() && candidate.reversed() != first.reversed()
                })
                .or_else(|| {
                    remaining
                        .iter()
                        .position(|candidate| !candidate.is_consumed())
                });
            let edge_id = checked_edge_id(edge_count)?;
            assign_edge_id(&mut face_edge_ids, first, edge_id);
            if let Some(partner) = partner {
                let partner = i + 1 + partner;
                assign_edge_id(&mut face_edge_ids, group[partner], edge_id);
                // The upstream consumed-face sentinel is -1.
                group[partner].packed = CONSUMED_EDGE_USE;
            }
            edge_count = edge_count.checked_add(1).ok_or_else(edge_range_error)?;
        }
        group_start = group_end;
    }

    Ok(MeshTopology {
        face_edge_ids,
        edge_count,
    })
}

/// `its_face_edge_ids(its, face_neighbors, true, &num_edges)` (`TriangleMesh.cpp:648-687`).
pub(super) fn face_edge_ids_from_neighbors(
    triangles: &[[u32; 3]],
    face_neighbors: &[[Option<usize>; 3]],
) -> Result<(Vec<[u32; 3]>, u32), SliceError> {
    let mut out = vec![[0_u32; 3]; face_neighbors.len()];
    let mut last_edge_id = 0_u64;
    for (face, (triangle, neighbors)) in triangles.iter().zip(face_neighbors).enumerate() {
        for (local, &neighbor) in neighbors.iter().enumerate() {
            match neighbor {
                Some(other) if other > face => {
                    let edge_id = checked_edge_id(last_edge_id)?;
                    last_edge_id = last_edge_id.checked_add(1).ok_or_else(edge_range_error)?;
                    let a = triangle[local];
                    let b = triangle[(local + 1) % 3];
                    let other_tri = triangles[other];
                    let other_local = triangle_edge_index(other_tri, b, a)
                        .or_else(|| triangle_edge_index(other_tri, a, b))
                        .expect("neighbor face shares edge");
                    out[face][local] = edge_id;
                    out[other][other_local] = edge_id;
                }
                None => {
                    let edge_id = checked_edge_id(last_edge_id)?;
                    last_edge_id = last_edge_id.checked_add(1).ok_or_else(edge_range_error)?;
                    out[face][local] = edge_id;
                }
                Some(_) => {}
            }
        }
    }
    Ok((out, checked_edge_id(last_edge_id)?))
}

fn triangle_edge_index(triangle: [u32; 3], start: u32, end: u32) -> Option<usize> {
    (0..3).find(|&edge| triangle[edge] == start && triangle[(edge + 1) % 3] == end)
}

/// `its_is_splittable` (MeshSplitImpl.hpp:203): some face is not reachable
/// from face 0 across shared edges. Edge ids stay `usize` here, so unlike
/// `index_mesh_edges` this check has no range-error path.
pub(crate) fn has_second_patch<T: Copy + Eq + Ord + std::hash::Hash>(triangles: &[[T; 3]]) -> bool {
    if triangles.len() <= 1 {
        return false;
    }
    let mut first_face: std::collections::HashMap<(T, T), usize> = std::collections::HashMap::new();
    let mut neighbors = vec![Vec::new(); triangles.len()];
    for (face, triangle) in triangles.iter().enumerate() {
        for local_edge in 0..3 {
            let start = triangle[local_edge];
            let end = triangle[(local_edge + 1) % 3];
            let key = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            if let Some(other) = first_face.insert(key, face) {
                neighbors[face].push(other);
                neighbors[other].push(face);
            }
        }
    }
    let mut visited = vec![false; triangles.len()];
    let mut stack = vec![0];
    visited[0] = true;
    while let Some(face) = stack.pop() {
        for neighbor in &neighbors[face] {
            if !std::mem::replace(&mut visited[*neighbor], true) {
                stack.push(*neighbor);
            }
        }
    }
    visited.contains(&false)
}

fn sorted_edge_uses(triangles: &[[u32; 3]]) -> Vec<EdgeUse> {
    let mut uses = Vec::with_capacity(triangles.len() * 3);
    for (face, triangle) in triangles.iter().enumerate() {
        for local_edge in 0..3 {
            let start = triangle[local_edge];
            let end = triangle[(local_edge + 1) % 3];
            let (low, high, reversed) = if start <= end {
                (start, end, false)
            } else {
                (end, start, true)
            };
            uses.push(EdgeUse::new(low, high, face, local_edge, reversed));
        }
    }
    // TriangleMesh.cpp:531/558: compare endpoints only with the reference sort.
    fixed_gcc_sort_by(&mut uses, |left, right| left.key_u64() < right.key_u64());
    uses
}

pub(super) fn checked_edge_id(edge_index: u64) -> Result<u32, SliceError> {
    u32::try_from(edge_index).map_err(|_| edge_range_error())
}

fn equal_key_group_end(uses: &[EdgeUse], group_start: usize) -> usize {
    let key = uses[group_start].key_u64();
    let mut group_end = group_start + 1;
    while group_end < uses.len() && uses[group_end].key_u64() == key {
        group_end += 1;
    }
    group_end
}

fn assign_edge_id(face_edge_ids: &mut [[u32; 3]], edge_use: EdgeUse, edge_id: u32) {
    face_edge_ids[edge_use.face()][edge_use.local_edge()] = edge_id;
}

fn edge_range_error() -> SliceError {
    SliceError::InvalidInput("project mesh edge count exceeds supported range".to_owned())
}
