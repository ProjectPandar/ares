//! Boundary reconstruction between `orient_soup` and `fill_holes`
//! (`MeshRepair.cpp:1046–1065`, CGAL `merge_border_vertices.h`).

use std::collections::{HashMap, HashSet, hash_map::Entry};

use super::{Face, Vertex, orient};

/// A simple boundary can share a vertex with a closed fan. Split such
/// fans before closing cracks or filling holes (MeshRepair.cpp:1034–1065).
pub(super) fn prepare_open(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    provenance: &mut Vec<Vec<usize>>,
) -> Option<Vec<Vec<usize>>> {
    if super::oriented_manifold(faces).is_none() {
        *faces = orient::orient_cleaned(vertices, faces, true)?;
    }
    prepare_split(vertices, faces, provenance)
}

pub(super) fn rings(faces: &[Face]) -> Option<Vec<Vec<usize>>> {
    boundary(faces)?.cycles()
}

/// Each border halfedge has a unique target after fan splitting. Keep
/// that index as its identity until all successor swaps are complete.
struct Boundary {
    order: Vec<usize>,
    next: HashMap<usize, usize>,
}

/// Single-use edges in first-use order represent CGAL's border halfedges
/// in mesh order, directed opposite their incident face.
fn boundary(faces: &[Face]) -> Option<Boundary> {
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
    let mut order = Vec::new();
    for (from, to) in edges.into_iter().flatten() {
        if next.insert(to, from).is_some() {
            return None;
        }
        order.push(from);
    }
    Some(Boundary { order, next })
}

impl Boundary {
    /// Re-scan the mesh after a rejoin. The next unvisited halfedge in
    /// mesh order starts each loop (CGAL `border.h:247–262`).
    fn cycles(&self) -> Option<Vec<Vec<usize>>> {
        let mut visited = HashSet::new();
        let mut rings = Vec::new();
        for &start in &self.order {
            if visited.contains(&start) {
                continue;
            }
            let mut ring = Vec::new();
            let mut current = start;
            while visited.insert(current) {
                ring.push(current);
                current = *self.next.get(&current)?;
            }
            if current != start || ring.len() < 3 {
                return None;
            }
            rings.push(ring);
        }
        (visited.len() == self.order.len()).then_some(rings)
    }
}

pub(super) fn prepare_split(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    provenance: &mut Vec<Vec<usize>>,
) -> Option<Vec<Vec<usize>>> {
    super::cracks::close(vertices, faces, provenance)?;
    let saved_faces = faces.clone();
    let saved_provenance = provenance.clone();
    super::degenerate::remove(vertices, faces, provenance);
    let mut border = match boundary(faces) {
        Some(border) => border,
        None => {
            // Border degenerate faces can leave two border edges on one
            // vertex, which this face-list boundary has no target key for.
            // Keep the faces so the existing open fill path can still
            // classify and drop flat shells instead of refusing.
            *faces = saved_faces;
            *provenance = saved_provenance;
            boundary(faces)?
        }
    };
    let rings = border.cycles()?;
    let mut neighbours = None;
    let mut remap = HashMap::new();
    for ring in &rings {
        for group in candidates(vertices, ring) {
            let adjacency = neighbours.get_or_insert_with(|| neighbours_of(faces));
            merge_group(ring, &group, &mut border, adjacency, &mut remap);
        }
    }
    if remap.is_empty() {
        return Some(rings);
    }
    let mut rejoined = border.cycles()?;
    for vertex in faces
        .iter_mut()
        .flatten()
        .chain(rejoined.iter_mut().flatten())
    {
        if let Some(&kept) = remap.get(vertex) {
            *vertex = kept;
        }
    }
    Some(rejoined)
}

fn merge_group(
    ring: &[usize],
    group: &[usize],
    border: &mut Boundary,
    neighbours: &mut HashMap<usize, HashSet<usize>>,
    remap: &mut HashMap<usize, usize>,
) {
    let kept = ring[group[0]];
    for &position in &group[1..] {
        let other = ring[position];
        if merge_into(neighbours, kept, other) {
            remap.insert(other, kept);
            let [Some(left), Some(right)] = border.next.get_disjoint_mut([&kept, &other]) else {
                unreachable!("distinct targets in a boundary cycle");
            };
            std::mem::swap(left, right);
        }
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
