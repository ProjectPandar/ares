//! Boundary reconstruction between `orient_soup` and `fill_holes`
//! (`MeshRepair.cpp:1046–1065`, CGAL `merge_border_vertices.h`).

use std::collections::{HashMap, HashSet};

use super::{Face, Vertex, surface::Surface};

/// Rejoin vertices the orientation split, so each gap is one loop
/// (`:1064`). Returns the loops as border edges.
pub(super) fn rejoin(vertices: &[Vertex], surface: &mut Surface) -> Vec<Vec<usize>> {
    let mut neighbours = None;
    let mut remap = HashMap::new();
    for cycle in surface.cycles() {
        let targets: Vec<_> = cycle
            .iter()
            .map(|&edge| kept(&remap, surface.ends(edge).1))
            .collect();
        let pairs = candidates(vertices, &targets)
            .into_iter()
            .flat_map(|group| {
                let first = group[0];
                group.into_iter().skip(1).map(move |other| (first, other))
            });
        for (first, other) in pairs {
            let adjacency = neighbours.get_or_insert_with(|| neighbours_of(&surface.faces));
            if !merge_into(adjacency, targets[first], targets[other]) {
                continue;
            }
            remap.insert(targets[other], targets[first]);
            surface.free_vertices.push(targets[other]);
            let next = |i: usize| surface.borders[&cycle[i]].next;
            let (left, right) = (next(first), next(other));
            surface.link(cycle[first], right);
            surface.link(cycle[other], left);
        }
    }
    for vertex in surface.faces.iter_mut().flatten() {
        *vertex = kept(&remap, *vertex);
    }
    surface.cycles()
}

fn kept(remap: &HashMap<usize, usize>, mut vertex: usize) -> usize {
    while let Some(&next) = remap.get(&vertex) {
        vertex = next;
    }
    vertex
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

/// Skip one vertex, a null edge or a pair with a common neighbour. Earlier merges
/// change the neighbours consulted by later candidates on the same mesh.
fn merge_into(neighbours: &mut HashMap<usize, HashSet<usize>>, kept: usize, other: usize) -> bool {
    if kept == other
        || neighbours[&kept].contains(&other)
        || !neighbours[&kept].is_disjoint(&neighbours[&other])
    {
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
