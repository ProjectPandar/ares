//! The exact-only branch of `MeshRepair.cpp::repair_its`.
use std::collections::{HashMap, HashSet, hash_map::Entry};

use super::{Face, SliceError, Vertex, coordinate_key, cross, dot, minus, unsupported};

mod cdt2;
mod front;
mod merge_vertices;
mod multi;
mod orient;
mod planar;
mod quad;
mod resolve;
mod self_intersection;
mod weld_border;

pub(super) const OPEN_SHELL: &str =
    "STL repair requires one closed consistently wound shell after exact cleanup";

pub(super) fn exact_cleanup(
    vertices: &[Vertex],
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    let components = multi::partition(vertices.len(), faces);
    if components.len() > 1 {
        return multi::admit_unchanged(vertices, faces, &components)
            .map(|()| (0..faces.len()).map(|i| vec![i]).collect());
    }
    exact_single(vertices, faces)
}

/// Sliced-route entry point: the exact cleanup above, plus closed-shell
/// takes (`front.rs`, upstream's first repair step) with winding
/// reorientation (`orient.rs`) and the exact-planar hole fill
/// (`planar.rs`) when the only refusal is the closed-shell reason.
/// Both the sliced route and the raw STL export route call this
/// entry. Returns one provenance group per output face; filled
/// faces have no source face and carry an empty group, while
/// reoriented faces keep their cleaned-face group (flips move no
/// face between groups).
pub(super) fn exact_cleanup_sliced(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    let original = faces.clone();
    let vertex_count = vertices.len();
    match exact_cleanup(vertices, faces) {
        Ok(provenance) => Ok(provenance),
        Err(error) => {
            *faces = original.clone();
            // Weld-border ladder on the cleaned soup
            // (`MeshRepair.cpp:1089-1100`): closed parts have no
            // border vertices, so whole-soup welding reaches only
            // the remainder, as upstream's take-then-ladder order.
            // Attempt provenance maps back to the original faces.
            let (ladder_faces, ladder_provenance) =
                match weld_border::laddered_soup(vertices, &original) {
                    Some(pair) => pair,
                    None => (
                        original.clone(),
                        (0..original.len()).map(|index| vec![index]).collect(),
                    ),
                };
            let map_provenance =
                |groups: Vec<Vec<usize>>| weld_border::remap_provenance(&ladder_provenance, groups);
            *faces = ladder_faces.clone();
            if let Ok(provenance) = front::take_closed_repair(vertices, faces) {
                return Ok(map_provenance(provenance));
            }
            if let Ok(provenance) = orient::orient_faces(vertices, faces) {
                return Ok(map_provenance(provenance));
            }
            // A failed orientation may have appended duplicated
            // vertices (fan splitting); the hole fill below works on
            // the original vertex array.
            vertices.truncate(vertex_count);
            *faces = ladder_faces.clone();
            if let Ok(provenance) = merge_vertices::orient_then_fill(vertices, faces) {
                return Ok(map_provenance(provenance));
            }
            // A failed orient-then-fill may have appended duplicated
            // vertices (fan splitting); the hole fill below works on
            // the original vertex array.
            vertices.truncate(vertex_count);
            *faces = ladder_faces;
            match planar::fill_planar_holes(vertices, faces) {
                Ok(provenance) if !provenance.is_empty() => Ok(map_provenance(provenance)),
                _ => {
                    *faces = original;
                    Err(error)
                }
            }
        }
    }
}

fn exact_single(vertices: &[Vertex], faces: &mut Vec<Face>) -> Result<Vec<Vec<usize>>, SliceError> {
    if !one_soup(vertices.len(), faces) {
        return Err(unsupported(
            "STL repair requires one vertex-connected input shell",
        ));
    }
    // clean_soup uses the lowest original index for exact coincident vertices.
    let merged = merged_indices(vertices);
    let (mut cleaned, provenance) = cleaned_faces(faces, &merged)?;
    let Some(used) = closed_shell(&cleaned) else {
        return Err(unsupported(OPEN_SHELL));
    };
    let (convex, flat) = outward_convex(vertices, &cleaned, used);
    if flat {
        return Err(unsupported(
            "STL repair requires an outward convex shell enclosing volume",
        ));
    }
    // Closed oriented shells Native takes unchanged
    // (`MeshRepair.cpp:340-366`) are admitted without the convexity gate
    // only when proven free of proper self-intersections; shells Native
    // would repair locally (`MeshRepair.cpp:850-874`) stay refused here.
    // The one exception mirrors upstream's own bail: when over 5% of
    // faces properly intersect, upstream leaves the shell to slicing
    // (`MeshRepair.cpp:858-862`). CGAL's pair set is a superset of the
    // proper pairs counted here (closed contact included), so a proper
    // count over 5% implies the CGAL count is over 5% too and upstream
    // bails, leaving the mesh unchanged.
    if !convex {
        let distinct = self_intersection::proper_intersecting_faces(vertices, &cleaned);
        if distinct > 0 && 20 * distinct <= cleaned.len() {
            return Err(unsupported(
                "STL repair requires a self-intersection-free shell",
            ));
        }
    }
    if cleaned != *faces {
        if closed_shell(faces).is_some() {
            return Err(unsupported(
                "STL repair cannot weld an already closed indexed shell",
            ));
        }
        // CGAL's add_face records the closing halfedge. MeshRepair.cpp:1175–1177
        // exports its source, its target, then the next halfedge's target.
        for face in &mut cleaned {
            face.rotate_right(1);
        }
        *faces = cleaned;
    }
    Ok(provenance)
}

pub(super) fn merged_indices(vertices: &[Vertex]) -> Vec<usize> {
    let mut index = HashMap::new();
    vertices
        .iter()
        .enumerate()
        .map(|(i, &p)| *index.entry(coordinate_key(p)).or_insert(i))
        .collect()
}

pub(super) fn cleaned_faces(
    faces: &[Face],
    merged: &[usize],
) -> Result<(Vec<Face>, Vec<Vec<usize>>), SliceError> {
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
    Ok((cleaned, provenance))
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

fn one_soup(vertices: usize, faces: &[Face]) -> bool {
    let mut parents: Vec<_> = (0..vertices).collect();
    for &[a, b, c] in faces {
        union(&mut parents, a, b);
        union(&mut parents, a, c);
    }
    let root = find(&mut parents, faces[0][0]);
    faces.iter().all(|f| find(&mut parents, f[0]) == root)
}

fn closed_shell(faces: &[Face]) -> Option<HashSet<usize>> {
    let mut parents: Vec<_> = (0..faces.len()).collect();
    let mut fans: Vec<_> = (0..3 * faces.len()).collect();
    let mut edges = HashMap::new();
    let mut used = HashSet::new();
    for (i, &[a, b, c]) in faces.iter().enumerate() {
        used.extend([a, b, c]);
        for (pos, (from, to)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
            if from == to {
                return None;
            }
            let forward = from < to;
            match edges.entry((from.min(to), from.max(to))) {
                Entry::Vacant(entry) => {
                    entry.insert(Some((i, forward, pos)));
                }
                Entry::Occupied(mut entry) => {
                    let (other, _, other_pos) = entry
                        .get_mut()
                        .take()
                        .filter(|&(_, dir, _)| dir != forward)?;
                    union(&mut parents, i, other);
                    // Fans join corners across a paired edge
                    // (`MeshRepair.cpp:234-236`).
                    let (c1, c2) = (3 * i + pos, 3 * other + other_pos);
                    union(&mut fans, c1, c2 - c2 % 3 + (c2 + 1) % 3);
                    union(&mut fans, c1 - c1 % 3 + (c1 + 1) % 3, c2);
                }
            }
        }
    }
    // Closed parts have no open or bad faces and no pinched vertex
    // (`MeshRepair.cpp:340-366,243-250`); genus is not restricted.
    let mut fan_of = HashMap::new();
    for (i, face) in faces.iter().enumerate() {
        for (pos, &v) in face.iter().enumerate() {
            let root = find(&mut fans, 3 * i + pos);
            match fan_of.entry(v) {
                Entry::Vacant(entry) => {
                    entry.insert(root);
                }
                Entry::Occupied(entry) if *entry.get() != root => return None,
                Entry::Occupied(_) => {}
            }
        }
    }
    (faces.len() >= 4
        && edges.values().all(Option::is_none)
        && (0..faces.len()).all(|i| find(&mut parents, i) == 0))
    .then_some(used)
}

/// Vertices used by `faces` when every edge is paired exactly twice
/// in opposite directions. Unlike `closed_shell` this does not
/// require one fan per vertex: upstream accepts a filled mesh by
/// edge pairing (`CGAL::is_closed`) even when a vertex carries two
/// fans after filling.
pub(super) fn closed_edges(faces: &[Face]) -> Option<HashSet<usize>> {
    if faces.len() < 4 {
        return None;
    }
    let mut edges: HashMap<(usize, usize), Option<bool>> = HashMap::new();
    let mut used = HashSet::new();
    for &[a, b, c] in faces {
        used.extend([a, b, c]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from == to {
                return None;
            }
            let forward = from < to;
            match edges.entry((from.min(to), from.max(to))) {
                Entry::Vacant(entry) => {
                    entry.insert(Some(forward));
                }
                Entry::Occupied(mut entry) => match entry.get_mut().take() {
                    Some(previous) if previous != forward => {}
                    _ => return None,
                },
            }
        }
    }
    edges.values().all(Option::is_none).then_some(used)
}

fn outward_convex(vertices: &[Vertex], faces: &[Face], used: HashSet<usize>) -> (bool, bool) {
    let used: Vec<_> = used
        .into_iter()
        .map(|i| (i, vertices[i].map(f64::from)))
        .collect();
    let origin = vertices[faces[0][0]].map(f64::from);
    let mut area = 0.0;
    let mut volume = 0.0;
    let mut convex = true;
    for face in faces {
        let [a, b, c] = face.map(|i| vertices[i].map(f64::from));
        let normal = cross(minus(b, a), minus(c, a));
        if normal == [0.0; 3] {
            // A zero-area face keeps the shell on the refusal path.
            convex = false;
            area = f64::NAN;
            continue;
        }
        if used
            .iter()
            .any(|&(i, p)| !face.contains(&i) && dot(normal, minus(p, a)) > 0.0)
        {
            convex = false;
        }
        area += dot(normal, normal).sqrt() * 0.5;
        volume += dot(normal, minus(a, origin)) / 6.0;
    }
    let diagonal = std::array::from_fn(|i| {
        let (min, max) = vertices
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), p| {
                (min.min(p[i]), max.max(p[i]))
            });
        f64::from(max) - f64::from(min)
    });
    // Same dimension-scaled flat-shell cutoff as repair_soup.
    let cutoff = 0.1 * (1e-4 * dot(diagonal, diagonal).sqrt()) * area;
    let flat = volume.partial_cmp(&cutoff) != Some(std::cmp::Ordering::Greater);
    (convex, flat)
}
