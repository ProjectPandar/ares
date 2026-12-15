//! Open surface repair between fan splitting and duplicate merging
//! (MeshRepair.cpp:634-643,1059-1065).

use std::collections::{HashMap, HashSet};

use super::{Face, Vertex, cross, dot, find, front, merge_vertices, minus, union};

mod project;
mod snap;
mod stitch;

type Point = [f64; 3];
type Key = [u64; 3];
type Cycle = Vec<Edge>;

#[derive(Clone, Copy)]
struct Edge {
    from: usize,
    to: usize,
    face: usize,
}

fn key(p: Point) -> Key {
    p.map(|x| if x == 0.0 { 0 } else { x.to_bits() })
}

fn ordered<T: Ord>(a: T, b: T) -> (T, T) {
    if a < b { (a, b) } else { (b, a) }
}

fn distance_squared(a: Point, b: Point) -> f64 {
    let d = minus(a, b);
    dot(d, d)
}

/// Match each border halfedge to its incident face. Its direction is
/// opposite the edge in that face, and its target starts the cycle.
fn borders(faces: &[Face]) -> Option<Vec<Cycle>> {
    let rings = merge_vertices::rings(faces)?;
    let mut incident = HashMap::new();
    for ring in &rings {
        let mut from = *ring.last()?;
        for &to in ring {
            incident.insert((to, from), None);
            from = to;
        }
    }
    for (i, &[a, b, c]) in faces.iter().enumerate() {
        for pair in [(a, b), (b, c), (c, a)] {
            if let Some(index) = incident.get_mut(&pair) {
                *index = Some(i);
            }
        }
    }
    let mut cycles = Vec::with_capacity(rings.len());
    for ring in rings {
        let mut cycle = Vec::with_capacity(ring.len());
        let mut from = *ring.last()?;
        for to in ring {
            cycle.push(Edge {
                from,
                to,
                face: incident[&(to, from)]?,
            });
            from = to;
        }
        cycles.push(cycle);
    }
    Some(cycles)
}

pub(super) fn close(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    provenance: &mut Vec<Vec<usize>>,
) -> Option<()> {
    let mut cycles = borders(faces)?;
    if cycles.is_empty() {
        // A closed input that failed shell admission must not retry as a hole.
        return None;
    }
    let mut points: Vec<_> = vertices.iter().map(|p| p.map(f64::from)).collect();
    if reverse_components(&points, faces, &cycles) {
        cycles = borders(faces)?;
        cycles = stitch::run(&points, faces, cycles)?;
    }
    cycles = stitch::run(&points, faces, cycles)?;
    if !cycles.is_empty() {
        let tolerance = front::soup_tolerance(vertices);
        let locks = snap::positions(&mut points, faces, &cycles, tolerance);
        let splits = project::projections(&points, &cycles, &locks, tolerance);
        project::split(&mut points, faces, provenance, splits);
        cycles = borders(faces)?;
        stitch::run(&points, faces, cycles)?;
        publish(vertices, faces, &points);
    }
    Some(())
}

/// Only append moved or new points. Truncating on a failed fill then
/// restores the caller's mesh, including vertices shared before a cut.
fn publish(vertices: &mut Vec<Vertex>, faces: &mut [Face], points: &[Point]) {
    let original = vertices.len();
    let mut remap = HashMap::new();
    for v in faces.iter_mut().flatten() {
        let p = points[*v].map(|x| x as f32);
        if *v >= original || vertices[*v] != p {
            *v = *remap.entry(*v).or_insert_with(|| {
                vertices.push(p);
                vertices.len() - 1
            });
        }
    }
}

/// CGAL orientation.h:1483-1524 filters a repeated edge in either
/// direction within one cycle before testing directed matches globally.
fn directed_matches(points: &[Point], cycles: &[Cycle]) -> HashMap<(Key, Key), Vec<usize>> {
    let mut matches: HashMap<_, Vec<_>> = HashMap::new();
    for (index, edges) in cycles.iter().enumerate() {
        let mut local = HashMap::new();
        for edge in edges {
            let (a, b) = (key(points[edge.from]), key(points[edge.to]));
            local
                .entry(ordered(a, b))
                .and_modify(|item| *item = None)
                .or_insert(Some((a, b)));
        }
        for pair in local.into_values().flatten() {
            matches.entry(pair).or_default().push(index);
        }
    }
    matches
}

/// Components share edges. Two components may still touch at a vertex.
fn face_components(faces: &[Face]) -> (Vec<usize>, Vec<usize>) {
    let mut parents: Vec<_> = (0..faces.len()).collect();
    let mut owner = HashMap::new();
    for (f, &[a, b, c]) in faces.iter().enumerate() {
        for (i, j) in [(a, b), (b, c), (c, a)] {
            if let Some(g) = owner.insert(ordered(i, j), f) {
                union(&mut parents, f, g);
            }
        }
    }
    let mut sizes = vec![0; faces.len()];
    for i in 0..faces.len() {
        sizes[find(&mut parents, i)] += 1;
    }
    (parents, sizes)
}

/// Select reversible neighbours largest first, breaking ties by the
/// first face in the component (orientation.h:1531-1619).
fn reverse_components(points: &[Point], faces: &mut [Face], cycles: &[Cycle]) -> bool {
    let matches = directed_matches(points, cycles);
    if !matches.values().any(|ids| ids.len() == 2) {
        return false;
    }
    let (component, sizes) = face_components(faces);
    let mut neighbors = HashMap::<usize, Vec<usize>>::new();
    let mut ignore = vec![false; cycles.len()];
    let mut owner = vec![0; cycles.len()];
    for ids in matches.values() {
        if ids.len() == 1 {
            continue;
        }
        if let &[i, j] = ids.as_slice() {
            let (a, b) = (component[cycles[i][0].face], component[cycles[j][0].face]);
            if a != b {
                owner[i] = a;
                owner[j] = b;
                neighbors.entry(a).or_default().push(b);
                neighbors.entry(b).or_default().push(a);
                continue;
            }
        }
        for &index in ids {
            ignore[index] = true;
        }
    }
    let mut eligible: HashSet<_> = owner
        .into_iter()
        .zip(ignore)
        .filter_map(|(id, ignored)| (!ignored).then_some(id))
        .collect();
    let mut queue: Vec<_> = eligible.iter().copied().collect();
    queue.sort_unstable_by_key(|&id| (std::cmp::Reverse(sizes[id]), id));
    let mut reverse = HashSet::new();
    for id in queue {
        if !eligible.contains(&id) {
            continue;
        }
        for &other in neighbors.get(&id).into_iter().flatten() {
            if eligible.remove(&other) {
                reverse.insert(other);
            }
        }
    }
    for (face, id) in faces.iter_mut().zip(component) {
        if reverse.contains(&id) {
            face.reverse();
        }
    }
    !reverse.is_empty()
}
