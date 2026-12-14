//! Merge duplicated vertices in boundary cycles
//! (`MeshRepair.cpp:1064`, CGAL
//! `merge_duplicated_vertices_in_boundary_cycles`), applied after
//! orienting fan-splits a soup and before filling: "Rejoin vertices
//! the orientation split where holes break their fan, so each gap
//! is one loop." This module runs the ported `orient_soup` core
//! over open cleaned soups, rejoins same-point vertices within
//! each boundary cycle under CGAL's `sanitize_candidates` rule
//! (`merge_border_vertices.h`: a group whose consecutive-position
//! intervals partially overlap another group's is dropped whole,
//! larger range first), then fills through the existing planar
//! fill. The CGAL orient fallback stays refused.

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
/// (`merge_border_vertices.h:150-196`): cycle vertices are grouped
/// by identical coordinates with their cycle positions, groups
/// whose consecutive-position intervals partially overlap another
/// group's are dropped (larger range first, rescanning after each
/// drop), and each surviving group merges to its first vertex.
fn merge_duplicated_in_boundary_cycles(vertices: &[Vertex], faces: &[Face]) -> Vec<Face> {
    let mut parents: Vec<usize> = (0..vertices.len()).collect();
    for cycle in boundary_cycles(vertices, faces) {
        let mut groups: Vec<Vec<(usize, usize)>> = Vec::new();
        let mut by_point: HashMap<[u32; 3], usize> = HashMap::new();
        for (position, &vertex) in cycle.iter().enumerate() {
            let key = coordinate_key(vertices[vertex]);
            match by_point.get(&key) {
                Some(&group) => groups[group].push((position, vertex)),
                None => {
                    by_point.insert(key, groups.len());
                    groups.push(vec![(position, vertex)]);
                }
            }
        }
        let mut candidates: Vec<Vec<(usize, usize)>> =
            groups.into_iter().filter(|group| group.len() > 1).collect();
        sanitize(&mut candidates);
        for group in &candidates {
            for &(_, other) in &group[1..] {
                union(&mut parents, group[0].1, other);
            }
        }
    }
    faces
        .iter()
        .map(|&face| face.map(|vertex| find(&mut parents, vertex)))
        .collect()
}

/// CGAL `sanitize_candidates`: drop the larger-range group whenever
/// a consecutive-position interval pair from two groups partially
/// overlaps (neither disjoint nor nested), restarting the scan
/// after each drop.
fn sanitize(groups: &mut Vec<Vec<(usize, usize)>>) {
    while let Some(drop) = overlapping_pair(groups) {
        groups.remove(drop);
    }
}

fn overlapping_pair(groups: &[Vec<(usize, usize)>]) -> Option<usize> {
    for first in 0..groups.len() {
        for second in first + 1..groups.len() {
            if partially_overlaps(&groups[first], &groups[second]) {
                return Some(larger_index(groups, first, second));
            }
        }
    }
    None
}

fn larger_index(groups: &[Vec<(usize, usize)>], first: usize, second: usize) -> usize {
    if range_of(&groups[first]) > range_of(&groups[second]) {
        first
    } else {
        second
    }
}

fn range_of(group: &[(usize, usize)]) -> usize {
    group.last().map_or(0, |last| last.0) - group.first().map_or(0, |head| head.0)
}

fn partially_overlaps(first: &[(usize, usize)], second: &[(usize, usize)]) -> bool {
    for pair in first.windows(2) {
        let (left1, right1) = (pair[0].0, pair[1].0);
        for other in second.windows(2) {
            let (left2, right2) = (other[0].0, other[1].0);
            if (left2 < left1 && left1 < right2 && right2 < right1)
                || (left1 < left2 && left2 < right1 && right1 < right2)
            {
                return true;
            }
        }
    }
    false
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
