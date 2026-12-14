//! Boundary reconstruction between `orient_soup` and `fill_holes`
//! (`MeshRepair.cpp:1046–1065`, CGAL `merge_border_vertices.h`).

use std::collections::{HashMap, HashSet, hash_map::Entry};

use super::{Face, Vertex, orient};

/// A consistently directed soup with simple boundaries already has the
/// loops the filler needs. Keep its edge indices, including chords between
/// loop vertices whose other incident fan is closed.
pub(super) fn prepare_open(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Option<Vec<Vec<usize>>> {
    if let Some(rings) = boundary_cycles(faces) {
        return Some(rings);
    }
    let original_count = vertices.len();
    *faces = orient::orient_cleaned(vertices, faces, true)?;
    let rings = boundary_cycles(faces)?;
    if vertices.len() == original_count {
        return Some(rings);
    }
    Some(merge_duplicates(vertices, faces, rings))
}

/// Walk opposite the face direction, starting at the target of the first
/// border halfedge in mesh order. Equal coordinates alone never connect
/// two separate cycles.
fn boundary_cycles(faces: &[Face]) -> Option<Vec<Vec<usize>>> {
    let mut uses = HashMap::new();
    let mut edges = Vec::new();
    let directed = faces.iter().flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)]);
    for (from, to) in directed {
        match uses.entry((from.min(to), from.max(to))) {
            Entry::Vacant(entry) => {
                entry.insert(edges.len());
                edges.push(Some((from, to)));
            }
            Entry::Occupied(entry) => {
                if edges[*entry.get()].take()? != (to, from) {
                    return None;
                }
            }
        }
    }
    let mut next = HashMap::new();
    let mut starts = Vec::new();
    for (from, to) in edges.into_iter().flatten() {
        if next.insert(to, from).is_some() {
            return None;
        }
        starts.push(from);
    }
    let mut rings = Vec::new();
    for start in starts {
        if !next.contains_key(&start) {
            continue;
        }
        let mut ring = Vec::new();
        let mut current = start;
        loop {
            ring.push(current);
            current = next.remove(&current)?;
            if current == start {
                break;
            }
        }
        if ring.len() < 3 {
            return None;
        }
        rings.push(ring);
    }
    next.is_empty().then_some(rings)
}

fn merge_duplicates(
    vertices: &[Vertex],
    faces: &mut [Face],
    rings: Vec<Vec<usize>>,
) -> Vec<Vec<usize>> {
    let mut neighbours = None;
    let mut remap = HashMap::new();
    let mut result = Vec::new();
    for mut ring in rings {
        let groups = candidates(vertices, &ring);
        if groups.is_empty() {
            result.push(ring);
            continue;
        }
        let adjacency = neighbours.get_or_insert_with(|| neighbours_of(faces));
        let mut next: Vec<_> = (1..ring.len()).chain([0]).collect();
        for group in groups {
            merge_group(&mut ring, &mut next, &group, adjacency, &mut remap);
        }
        collect_rings(&ring, &next, &mut result);
    }
    if !remap.is_empty() {
        for vertex in faces.iter_mut().flatten() {
            if let Some(&kept) = remap.get(vertex) {
                *vertex = kept;
            }
        }
    }
    result
}

fn merge_group(
    ring: &mut [usize],
    next: &mut [usize],
    group: &[usize],
    neighbours: &mut HashMap<usize, HashSet<usize>>,
    remap: &mut HashMap<usize, usize>,
) {
    let first = group[0];
    let kept = ring[first];
    for &position in &group[1..] {
        let other = ring[position];
        if merge_into(neighbours, kept, other) {
            remap.insert(other, kept);
            ring[position] = kept;
            // CGAL swaps the outgoing halfedges at the two targets.
            next.swap(first, position);
        }
    }
}

fn collect_rings(ring: &[usize], next: &[usize], result: &mut Vec<Vec<usize>>) {
    let mut visited = vec![false; ring.len()];
    for start in 0..ring.len() {
        if visited[start] {
            continue;
        }
        let mut cycle = Vec::new();
        let mut position = start;
        while !visited[position] {
            visited[position] = true;
            cycle.push(ring[position]);
            position = next[position];
        }
        result.push(cycle);
    }
}

fn neighbours_of(faces: &[Face]) -> HashMap<usize, HashSet<usize>> {
    let mut neighbours: HashMap<usize, HashSet<usize>> = HashMap::new();
    for &[a, b, c] in faces {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            neighbours.entry(u).or_default().insert(v);
            neighbours.entry(v).or_default().insert(u);
        }
    }
    neighbours
}

/// Skip a null edge or a pair with a common neighbour. Earlier merges
/// change the neighbours consulted by later candidates on the same mesh.
fn merge_into(neighbours: &mut HashMap<usize, HashSet<usize>>, kept: usize, other: usize) -> bool {
    if neighbours[&kept].contains(&other) || !neighbours[&kept].is_disjoint(&neighbours[&other]) {
        return false;
    }
    for adjacent in neighbours.remove(&other).expect("boundary vertex") {
        let links = neighbours.get_mut(&adjacent).expect("incident edge");
        links.remove(&other);
        links.insert(kept);
        neighbours.entry(kept).or_default().insert(adjacent);
    }
    true
}

/// Group by point in lexicographic order, keeping the positions within
/// each group in boundary order (`Less_on_point_of_target`).
fn candidates(vertices: &[Vertex], ring: &[usize]) -> Vec<Vec<usize>> {
    let point = |i: usize| vertices[ring[i]];
    let mut order: Vec<_> = (0..ring.len()).collect();
    order.sort_by(|&a, &b| {
        point(a)
            .partial_cmp(&point(b))
            .expect("finite mesh coordinates")
    });
    let mut groups: Vec<_> = order
        .chunk_by(|&a, &b| point(a) == point(b))
        .filter(|group| group.len() > 1)
        .map(<[usize]>::to_vec)
        .collect();
    while let Some(drop) = conflicting_group(&groups) {
        groups.remove(drop);
    }
    groups
}

/// `sanitize_candidates` restarts after dropping the larger span. Its
/// second-group scan starts at the interval index plus one (CGAL 6.2).
fn conflicting_group(groups: &[Vec<usize>]) -> Option<usize> {
    let span = |group: &[usize]| group[group.len() - 1] - group[0];
    for (first, group) in groups
        .iter()
        .enumerate()
        .take(groups.len().saturating_sub(1))
    {
        for (i, interval) in group.windows(2).enumerate() {
            let conflict = groups
                .iter()
                .enumerate()
                .skip(i + 1)
                .find(|(_, other)| other.windows(2).any(|pair| crosses(interval, pair)));
            let Some((second, other)) = conflict else {
                continue;
            };
            return Some(if span(group) > span(other) {
                first
            } else {
                second
            });
        }
    }
    None
}

fn crosses(a: &[usize], b: &[usize]) -> bool {
    (a[0] < b[0] && b[0] < a[1] && a[1] < b[1]) || (b[0] < a[0] && a[0] < b[1] && b[1] < a[1])
}
