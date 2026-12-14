//! Single-diagonal quadrilateral hole fill for the sliced repair
//! route (`MeshRepair.cpp:761-837` `fill_holes`, entry at `:827-831`;
//! validity predicate in CGAL `Triangulate_hole_polyline.h:176-243`).
//!
//! For a four-point loop exactly two triangulations exist. When
//! exactly one diagonal passes validity — no side is an existing
//! mesh edge between non-consecutive loop vertices and no triangle
//! is degenerate — every upstream phase that succeeds emits that
//! diagonal (see `docs/architecture/cli-repair-cdt2-hole-fill.md`),
//! so the sliced surface is decided without reproducing phase
//! internals. Zero or two passing diagonals stay refused.

use std::collections::HashMap;

use super::{Face, Vertex, cross, minus};

/// The two patch triangles for a four-point loop (in cycle order)
/// when exactly one diagonal passes validity against `faces`.
pub(super) fn quad_patch(vertices: &[Vertex], faces: &[Face], ring: &[usize]) -> Option<Vec<Face>> {
    let ring = upstream_start(faces, ring)?;
    let ring = ring.as_slice();
    let position: HashMap<usize, usize> = ring
        .iter()
        .enumerate()
        .map(|(index, &vertex)| (vertex, index))
        .collect();
    let mut existing: Vec<(usize, usize)> = Vec::new();
    for &[a, b, c] in faces {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if let (Some(&i), Some(&j)) = (position.get(&from), position.get(&to))
                && i != j
                && !consecutive(i, j)
            {
                existing.push((i.min(j), i.max(j)));
            }
        }
    }
    existing.sort_unstable();
    existing.dedup();
    let points: Vec<[f64; 3]> = ring
        .iter()
        .map(|&vertex| vertices[vertex].map(f64::from))
        .collect();
    let diagonal_02 = triangle_valid(&points, &existing, (0, 1, 2))
        && triangle_valid(&points, &existing, (0, 2, 3));
    let diagonal_13 = triangle_valid(&points, &existing, (0, 1, 3))
        && triangle_valid(&points, &existing, (1, 2, 3));
    let face = |a: usize, b: usize, c: usize| [ring[a], ring[b], ring[c]];
    match (diagonal_02, diagonal_13) {
        (true, false) => Some(vec![face(0, 1, 2), face(0, 2, 3)]),
        (false, true) => Some(vec![face(1, 2, 3), face(3, 0, 1)]),
        _ => None,
    }
}

/// Rotate the cycle to the loop start upstream walks from: the
/// target of the first border halfedge in mesh halfedge order,
/// which is the source of the first boundary edge in cleaned
/// face order for this loop. Face emission order and vertex
/// rotation then match the upstream tracer instead of depending
/// on cycle enumeration order.
pub(super) fn upstream_start(faces: &[Face], ring: &[usize]) -> Option<Vec<usize>> {
    let mut counts: HashMap<(usize, usize), usize> = HashMap::new();
    for &[a, b, c] in faces {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *counts.entry((from.min(to), from.max(to))).or_default() += 1;
        }
    }
    let start = faces
        .iter()
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
        .find(|&(from, to)| ring.contains(&from) && counts[&(from.min(to), from.max(to))] == 1)
        .map(|(from, _)| from)
        .expect("a hole loop always has a border edge");
    let at = ring.iter().position(|&vertex| vertex == start)?;
    Some(
        ring.iter()
            .cycle()
            .skip(at)
            .take(ring.len())
            .copied()
            .collect(),
    )
}

fn consecutive(i: usize, j: usize) -> bool {
    i + 1 == j || j + 1 == i || (i == 0 && j == 3) || (i == 3 && j == 0)
}

/// CGAL `Is_valid_existing_edges` plus the degenerate check: the
/// (v0, v1) and (v1, v2) sides are looked up unless consecutive,
/// and the (v2, v0) side is looked up as the reversed pair, which
/// a container of (min, max) pairs never holds.
fn triangle_valid(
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

/// Rotate the cycle to the target of the first border edge in
/// cleaned face order (the walk start the CDT2 phase's fan
/// average normal depends on).
pub(super) fn rotated_to_first_boundary_target(
    faces: &[Face],
    ring: &[usize],
) -> Option<Vec<usize>> {
    let mut counts: HashMap<(usize, usize), usize> = HashMap::new();
    for &[a, b, c] in faces {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *counts.entry((from.min(to), from.max(to))).or_default() += 1;
        }
    }
    let start = faces
        .iter()
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
        .find(|&(from, to)| ring.contains(&from) && counts[&(from.min(to), from.max(to))] == 1)
        .map(|(_from, to)| to)?;
    let at = ring.iter().position(|&vertex| vertex == start)?;
    Some(
        ring.iter()
            .cycle()
            .skip(at)
            .take(ring.len())
            .copied()
            .collect(),
    )
}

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
