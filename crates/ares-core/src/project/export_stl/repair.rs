//! `MeshRepair.cpp` for one volume.
use std::collections::{HashMap, hash_map::Entry};

use super::{Face, SliceError, cross, minus, unsupported};

type Vertex = [f64; 3];

/// CGAL adds from left to right, unlike Eigen.
fn dot([x, y, z]: Vertex, [a, b, c]: Vertex) -> f64 {
    x * a + y * b + z * c
}

fn coordinate_key(vertex: Vertex) -> [u64; 3] {
    vertex.map(|x| if x == 0.0 { 0.0 } else { x }.to_bits())
}

mod aabb_tree;
mod cdt;
mod cdt2;
mod cracks;
mod cubic;
mod degenerate;
mod dt3;
mod merge_vertices;
mod multi;
mod orient;
mod planar;
mod quad;
mod remesh;
mod select;
mod self_intersection;
mod shells;
mod soup;
mod surface;
mod unit;
mod weld_border;

const OPEN_SHELL: &str =
    "STL repair requires one closed consistently wound shell after exact cleanup";

pub(in crate::project) enum Failure {
    NoVolume,
    Unsupported(SliceError),
}

/// `MeshRepair.cpp::repair_its`. `None` means the input needs no change. On
/// failure ModelVolume::repair keeps the input mesh (Model.cpp:3029-3048).
pub(in crate::project) fn repair_volume(
    vertices: &mut Vec<super::Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Option<Vec<Vec<usize>>>, Failure> {
    let points: Vec<Vertex> = vertices.iter().map(|p| p.map(f64::from)).collect();
    Ok(soup::repair_soup(&points, faces)?.map(|repaired| {
        *vertices = repaired
            .vertices
            .iter()
            .map(|p| p.map(|x| x as f32))
            .collect();
        *faces = repaired.faces;
        repaired.sources
    }))
}

fn merged_indices(vertices: &[Vertex]) -> Vec<usize> {
    let mut index = HashMap::new();
    vertices
        .iter()
        .enumerate()
        .map(|(i, &p)| *index.entry(coordinate_key(p)).or_insert(i))
        .collect()
}

fn cleaned_faces(faces: &[Face], merged: &[usize]) -> (Vec<Face>, Vec<Vec<usize>>) {
    struct Entry {
        face: Face,
        source: usize,
        odd: bool,
    }
    let mut entries: Vec<Entry> = Vec::with_capacity(faces.len());
    for (source, face) in faces
        .iter()
        .enumerate()
        .map(|(source, face)| (source, face.map(|i| merged[i])))
    {
        let [a, b, c] = face;
        if a == b || b == c || a == c {
            continue;
        }
        entries.push(Entry {
            face,
            source,
            odd: (a > b) ^ (b > c) ^ (a > c),
        });
    }
    // Coincident groups in first-appearance order, entries in source
    // order (`MeshRepair.cpp:368-419`): a strict majority parity keeps
    // its first copy, an exact tie cancels every copy.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of: HashMap<Face, usize> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        let mut key = entry.face;
        key.sort_unstable();
        let group = *group_of.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(index);
    }
    let mut emit: Vec<Option<Vec<usize>>> = vec![None; entries.len()];
    let mut cancelled: Vec<usize> = Vec::new();
    for group in &groups {
        let num_odd = group.iter().filter(|&&i| entries[i].odd).count();
        if group.len() == 1 {
            emit[group[0]] = Some(vec![entries[group[0]].source]);
        } else if 2 * num_odd == group.len() {
            cancelled.push(group[0]);
        } else {
            let odd_wins = 2 * num_odd > group.len();
            let winners: Vec<usize> = group
                .iter()
                .copied()
                .filter(|&i| entries[i].odd == odd_wins)
                .collect();
            emit[winners[0]] = Some(winners.iter().map(|&i| entries[i].source).collect());
        }
    }
    // A tie restores its first copy when its vertex-connected region
    // has no surviving face (a two-sided export stays one-sided).
    if !cancelled.is_empty() {
        let mut parents: Vec<_> = (0..merged.len()).collect();
        for entry in &entries {
            union(&mut parents, entry.face[0], entry.face[1]);
            union(&mut parents, entry.face[0], entry.face[2]);
        }
        let mut survives = vec![false; merged.len()];
        for (index, entry) in entries.iter().enumerate() {
            if emit[index].is_some() {
                survives[find(&mut parents, entry.face[0])] = true;
            }
        }
        for &index in &cancelled {
            if !survives[find(&mut parents, entries[index].face[0])] {
                emit[index] = Some(vec![entries[index].source]);
            }
        }
    }
    let mut cleaned = Vec::with_capacity(entries.len());
    let mut provenance: Vec<Vec<usize>> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(group) = &emit[index] {
            cleaned.push(entry.face);
            provenance.push(group.clone());
        }
    }
    (cleaned, provenance)
}

fn find(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}

fn union(parents: &mut [usize], a: usize, b: usize) {
    let a = find(parents, a);
    let b = find(parents, b);
    parents[a.max(b)] = a.min(b);
}

/// `analyze_topology` (MeshRepair.cpp:217–251) allows single-use edges
/// but requires opposite twins and a single fan at each vertex. Returns
/// whether the faces are closed.
fn oriented_manifold(faces: &[Face]) -> Option<bool> {
    let mut fans: Vec<_> = (0..3 * faces.len()).collect();
    let mut edges = HashMap::new();
    for (i, &[a, b, c]) in faces.iter().enumerate() {
        for (pos, (from, to)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
            if from == to {
                return None;
            }
            let forward = from < to;
            match edges.entry((from.min(to), from.max(to))) {
                Entry::Vacant(entry) => {
                    entry.insert(Some((3 * i + pos, forward)));
                }
                Entry::Occupied(mut entry) => {
                    let (c2, _) = entry.get_mut().take().filter(|&(_, dir)| dir != forward)?;
                    let c1 = 3 * i + pos;
                    union(&mut fans, c1, c2 - c2 % 3 + (c2 + 1) % 3);
                    union(&mut fans, c1 - c1 % 3 + (c1 + 1) % 3, c2);
                }
            }
        }
    }
    let mut fan_of = HashMap::new();
    for (corner, &v) in faces.iter().flatten().enumerate() {
        let root = find(&mut fans, corner);
        if *fan_of.entry(v).or_insert(root) != root {
            return None;
        }
    }
    Some(edges.values().all(Option::is_none))
}
