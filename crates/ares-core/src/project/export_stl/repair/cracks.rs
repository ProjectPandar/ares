//! Open surface repair between fan splitting and duplicate merging
//! (MeshRepair.cpp:634-643,1059-1065).

use std::collections::{HashMap, HashSet};

use super::{Face, cross, dot, find, minus, surface::Surface, union};

mod aabb;
mod kd;
mod project;
mod snap;
mod stitch;

type Point = [f64; 3];
type Key = [u64; 3];
type Cycle = Vec<Edge>;

#[derive(Clone, Copy)]
struct Edge {
    id: usize,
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

/// `Construct_projected_point_3` on a segment.
fn project(p: Point, a: Point, b: Point) -> Point {
    let d = minus(b, a);
    let along = dot(d, minus(p, a));
    if along <= 0.0 {
        a
    } else if dot(d, minus(p, b)) >= 0.0 {
        b
    } else {
        let t = along / dot(d, d);
        std::array::from_fn(|i| a[i] + t * d[i])
    }
}

/// Border loops in `extract_boundary_cycles` order.
fn borders(surface: &Surface) -> Vec<Cycle> {
    let edge = |id| {
        let (from, to) = surface.ends(id);
        let face = surface.borders[&id].face;
        Edge { id, from, to, face }
    };
    let cycles = surface.cycles().into_iter();
    cycles
        .map(|cycle| cycle.into_iter().map(edge).collect())
        .collect()
}

pub(super) fn close(
    points: &mut Vec<Point>,
    surface: &mut Surface,
    provenance: &mut Vec<Vec<usize>>,
    tolerance: f64,
) {
    if reverse_components(points, surface) {
        stitch::run(points, surface);
    }
    stitch::run(points, surface);
    if surface.borders.is_empty() {
        return;
    }
    let cycles = borders(surface);
    let locks = snap::positions(points, &surface.faces, &cycles, tolerance);
    let splits = project::projections(points, &cycles, &locks, tolerance);
    project::split(points, surface, provenance, splits);
    stitch::run(points, surface);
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
fn reverse_components(points: &[Point], surface: &mut Surface) -> bool {
    let cycles = borders(surface);
    let matches = directed_matches(points, &cycles);
    if !matches.values().any(|ids| ids.len() == 2) {
        return false;
    }
    let (component, sizes) = face_components(&surface.faces);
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
    for (face, id) in component.iter().enumerate() {
        if reverse.contains(id) {
            surface.faces[face].reverse();
            surface.edges[face][..2].reverse();
        }
    }
    for border in surface.borders.values_mut() {
        if reverse.contains(&component[border.face]) {
            std::mem::swap(&mut border.next, &mut border.prev);
        }
    }
    !reverse.is_empty()
}
