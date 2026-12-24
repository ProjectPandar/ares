//! Existing-edge and triangle validity for mesh repair.

use std::collections::HashMap;

use super::{remesh::mesh::Mesh, self_intersection::exact_distance::exact_collinear_f64};

/// Mesh edges between loop positions that are not neighbors, as sorted
/// position pairs (`Triangulate_hole_polygon_mesh.h:146-176`).
pub(super) fn existing_edges(mesh: &Mesh, cycle: &[usize]) -> Vec<(usize, usize)> {
    let position: HashMap<usize, usize> = cycle
        .iter()
        .enumerate()
        .map(|(index, &h)| (mesh.target(h), index))
        .collect();
    let last = cycle.len() - 1;
    let mut existing = Vec::new();
    for (i, &h) in cycle.iter().enumerate() {
        for side in mesh.around_target(h) {
            if let Some(&j) = position.get(&mesh.source(side))
                && i + 1 < j
                && (i, j) != (0, last)
            {
                existing.push((i, j));
            }
        }
    }
    existing.sort_unstable();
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
    if exact_collinear_f64(points[v0], points[v1], points[v2]) {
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
