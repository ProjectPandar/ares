//! Boundary validity and face assembly for mesh repair.

use std::collections::HashMap;

use super::{Face, cross, minus};

/// Existing mesh edges between non-consecutive loop positions,
/// as sorted position pairs (`Triangulate_hole_polygon_mesh.h`).
pub(super) fn existing_edges(faces: &[Face], ring: &[usize]) -> Vec<(usize, usize)> {
    let position: HashMap<usize, usize> = ring
        .iter()
        .enumerate()
        .map(|(index, &vertex)| (vertex, index))
        .collect();
    let wrapped = |i: usize, j: usize| {
        i + 1 == j
            || j + 1 == i
            || (i == 0 && j == ring.len() - 1)
            || (j == 0 && i == ring.len() - 1)
    };
    let mut existing: Vec<(usize, usize)> = Vec::new();
    for &[a, b, c] in faces {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if let (Some(&i), Some(&j)) = (position.get(&from), position.get(&to))
                && i != j
                && !wrapped(i, j)
            {
                existing.push((i.min(j), i.max(j)));
            }
        }
    }
    existing.sort_unstable();
    existing.dedup();
    existing
}

/// The literal validity predicate on a sorted loop-index triple:
/// the (v0, v1) and (v1, v2) sides are looked up unless
/// consecutive, and the (v2, v0) side as the reversed pair.
pub(super) fn triangle_valid_sorted(
    points: &[[f64; 3]],
    existing: &[(usize, usize)],
    (v0, v1, v2): (usize, usize, usize),
) -> bool {
    let normal = cross(minus(points[v1], points[v0]), minus(points[v2], points[v0]));
    if normal == [0.0; 3] {
        return false;
    }
    if v0 + 1 != v1 && existing.binary_search(&(v0, v1)).is_ok() {
        return false;
    }
    if v1 + 1 != v2 && existing.binary_search(&(v1, v2)).is_ok() {
        return false;
    }
    !existing.binary_search(&(v2, v0)).is_ok()
}

/// Assemble filled faces per shell: cleaned faces of the shell in
/// cleaned order, then its patch faces. Upstream exports shells one
/// by one; the largest shell keeps its place in the mesh and its
/// patch faces are swapped into the removed shells' face slots
/// during garbage compaction (reversing them), while smaller shells
/// are copied in face order. Mirror that order here.
pub(super) fn assemble(
    components: &[Vec<usize>],
    cleaned: &[Face],
    patches: &mut [Vec<Face>],
    filled: &mut Vec<Face>,
    patch_counts: &mut Vec<usize>,
) {
    if components.len() > 1 {
        let mut largest = 0;
        for index in 1..components.len() {
            if components[index].len() + patches[index].len()
                > components[largest].len() + patches[largest].len()
            {
                largest = index;
            }
        }
        patches[largest].reverse();
    }
    for (component, shell_patches) in components.iter().zip(patches.iter()) {
        filled.extend(component.iter().map(|&index| cleaned[index]));
        patch_counts.push(shell_patches.len());
        filled.extend(shell_patches.iter().copied());
    }
}
