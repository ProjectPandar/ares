//! Merge duplicated vertices in boundary cycles
//! (`MeshRepair.cpp:1064`, CGAL
//! `merge_duplicated_vertices_in_boundary_cycles`), applied after
//! orienting fan-splits a soup and before filling: "Rejoin vertices
//! the orientation split where holes break their fan, so each gap
//! is one loop." This module runs the ported `orient_soup` core
//! over open cleaned soups (closed soups keep the existing orient
//! entry), rejoins same-point vertices within each boundary cycle
//! (skipping merges that would degenerate a face), then fills
//! through the existing planar fill and post-fill resolution. The
//! CGAL orient fallback stays refused.

use std::collections::{BTreeMap, HashMap};

use super::{
    Face, OPEN_SHELL, Vertex, cleaned_faces, coordinate_key, find, merged_indices, planar, union,
    unsupported,
};

/// Orient, rejoin boundary-cycle duplicates, and fill; on success
/// `faces` holds the filled mesh and the returned provenance groups
/// refer to the input faces. Fan-split vertex copies appended while
/// orienting stay appended (callers truncate on failure paths that
/// fall through to other entries).
pub(super) fn orient_then_fill(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, crate::SliceError> {
    let merged = merged_indices(vertices);
    let (cleaned, provenance) = cleaned_faces(faces, &merged)?;
    let Some(oriented) = super::orient::orient_cleaned(vertices, &cleaned) else {
        return Err(unsupported(OPEN_SHELL));
    };
    let rejoined = merge_duplicated_in_boundary_cycles(vertices, &oriented);
    let (filled, grouped) = planar::fill_cleaned(vertices, &rejoined, &provenance)?;
    *faces = filled;
    Ok(grouped)
}

/// Within each boundary cycle, merge vertices sharing one point
/// (`merge_border_vertices.h`): cycles are hole-directed walks over
/// single-use edges, following vertex identity first and exact
/// coordinates where a fan split broke the walk.
fn merge_duplicated_in_boundary_cycles(vertices: &[Vertex], faces: &[Face]) -> Vec<Face> {
    let mut parents: Vec<usize> = (0..vertices.len()).collect();
    for cycle in boundary_cycles(vertices, faces) {
        let mut by_point: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
        for &vertex in &cycle {
            by_point
                .entry(coordinate_key(vertices[vertex]))
                .or_default()
                .push(vertex);
        }
        for group in by_point.values() {
            for &other in &group[1..] {
                let (a, b) = (find(&mut parents, group[0]), find(&mut parents, other));
                if a != b && !merging_degenerates(faces, &parents, a, b) {
                    union(&mut parents, a, b);
                }
            }
        }
    }
    faces
        .iter()
        .map(|&face| face.map(|vertex| find(&mut parents, vertex)))
        .collect()
}

/// Merging roots `a` and `b` degenerates a face when some face
/// already carries corners from both sides.
fn merging_degenerates(faces: &[Face], parents: &[usize], a: usize, b: usize) -> bool {
    fn root(parents: &[usize], vertex: usize) -> usize {
        let mut parents = parents.to_vec();
        find(&mut parents, vertex)
    }
    faces.iter().any(|face| {
        let roots: Vec<usize> = face.iter().map(|&vertex| root(parents, vertex)).collect();
        roots.contains(&a) && roots.contains(&b)
    })
}

/// Hole-directed boundary cycles over single-use edges, in
/// deterministic edge order; a walk closes when it returns to the
/// start vertex by index or by exact coordinates (a fan-split
/// copy), and breaks at a vertex with no unused successor.
fn boundary_cycles(vertices: &[Vertex], faces: &[Face]) -> Vec<Vec<usize>> {
    let mut uses: BTreeMap<(usize, usize), Vec<(usize, usize)>> = BTreeMap::new();
    for &[a, b, c] in faces {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            uses.entry((from.min(to), from.max(to)))
                .or_default()
                .push((from, to));
        }
    }
    let mut edges: Vec<(usize, usize)> = uses
        .values()
        .filter(|uses| uses.len() == 1)
        .map(|uses| (uses[0].1, uses[0].0))
        .collect();
    edges.sort_unstable();
    let mut used = vec![false; edges.len()];
    let mut cycles = Vec::new();
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        let mut cycle = vec![edges[start].0];
        let mut current = start;
        loop {
            used[current] = true;
            let target = edges[current].1;
            if target == cycle[0] || vertices[target] == vertices[cycle[0]] {
                break;
            }
            cycle.push(target);
            let next = edges
                .iter()
                .enumerate()
                .find(|&(index, edge)| !used[index] && edge.0 == target)
                .or_else(|| {
                    edges
                        .iter()
                        .enumerate()
                        .find(|&(index, edge)| !used[index] && vertices[edge.0] == vertices[target])
                });
            let Some((index, _)) = next else { break };
            current = index;
            if cycle.len() > edges.len() {
                break;
            }
        }
        if cycle.len() >= 3 {
            cycles.push(cycle);
        }
    }
    cycles
}
