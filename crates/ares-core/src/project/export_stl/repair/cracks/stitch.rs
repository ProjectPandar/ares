//! CGAL stitch_borders.h:893-1116,1329-1388.

use std::collections::{HashMap, HashSet};

use super::{Cycle, Edge, Face, Point, borders, find, key, ordered, union};

type Pair = (Edge, Edge);

pub(super) fn run(points: &[Point], faces: &mut [Face], cycles: Vec<Cycle>) -> Option<Vec<Cycle>> {
    let cycles = within_cycles(points, faces, cycles)?;
    let pairs = collect(points, cycles.iter().flatten().copied());
    if !apply(points.len(), faces, pairs) {
        return Some(cycles);
    }
    within_cycles(points, faces, borders(faces)?)
}

fn within_cycles(
    points: &[Point],
    faces: &mut [Face],
    mut cycles: Vec<Cycle>,
) -> Option<Vec<Cycle>> {
    loop {
        let pairs = cycles.iter().flat_map(|cycle| zip(points, cycle)).collect();
        if !apply(points.len(), faces, pairs) {
            break;
        }
        cycles = borders(faces)?;
    }
    let pairs = cycles
        .iter()
        .flat_map(|cycle| collect(points, cycle.iter().copied()))
        .collect();
    if apply(points.len(), faces, pairs) {
        cycles = borders(faces)?;
    }
    Some(cycles)
}

fn compatible(points: &[Point], (a, b): Pair) -> bool {
    a.face != b.face
        && points[a.from] == points[b.to]
        && points[a.to] == points[b.from]
        && points[a.from] != points[a.to]
}

/// Start just after the representative halfedge. Zip outwards even
/// when another occurrence elsewhere would exclude the edge globally.
fn zip(points: &[Point], cycle: &Cycle) -> Vec<Pair> {
    let n = cycle.len();
    let mut pairs = Vec::new();
    let mut used = vec![false; n];
    for start in 1..=n {
        let (mut i, mut j) = (start % n, (start + 1) % n);
        while i != j && !used[i] && !used[j] && compatible(points, (cycle[i], cycle[j])) {
            pairs.push((cycle[i], cycle[j]));
            used[i] = true;
            used[j] = true;
            i = (i + n - 1) % n;
            j = (j + 1) % n;
        }
    }
    pairs
}

/// Pair in second-occurrence order. A third use invalidates the pair
/// even if two of the three directions are complementary (:344-377).
fn collect(points: &[Point], edges: impl Iterator<Item = Edge>) -> Vec<Pair> {
    let mut seen = HashMap::new();
    let mut pairs = Vec::new();
    for edge in edges {
        let p = ordered(key(points[edge.from]), key(points[edge.to]));
        match seen.entry(p) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert((edge, None));
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                let (first, slot) = entry.get_mut();
                if let Some(i) = *slot {
                    pairs[i] = None;
                } else {
                    *slot = Some(pairs.len());
                    let pair = (*first, edge);
                    pairs.push(compatible(points, pair).then_some(pair));
                }
            }
        }
    }
    pairs.into_iter().flatten().collect()
}

fn merged(count: usize, pairs: &[Pair]) -> Vec<usize> {
    let mut parent: Vec<_> = (0..count).collect();
    for &(a, b) in pairs {
        union(&mut parent, a.from, b.to);
        union(&mut parent, a.to, b.from);
    }
    parent
}

/// A post-merge edge can represent one old edge, or two border edges.
/// Exclude every pair touching vertices of any other collision (:713-792).
fn conflicts(parent: &mut [usize], faces: &[Face]) -> HashSet<usize> {
    let mut uses = HashMap::new();
    for &[a, b, c] in faces {
        for (i, j) in [(a, b), (b, c), (c, a)] {
            *uses.entry(ordered(i, j)).or_insert(0) += 1;
        }
    }
    let mut groups = HashMap::<_, Vec<_>>::new();
    for ((u, v), count) in uses {
        let after = ordered(find(parent, u), find(parent, v));
        groups.entry(after).or_default().push((u, v, count));
    }
    let mut blocked = HashSet::new();
    for edges in groups.values() {
        if !matches!(edges.as_slice(), [_] | [(_, _, 1), (_, _, 1)]) {
            for &(u, v, _) in edges {
                blocked.extend([u, v]);
            }
        }
    }
    blocked
}

fn apply(count: usize, faces: &mut [Face], mut pairs: Vec<Pair>) -> bool {
    if pairs.is_empty() {
        return false;
    }
    let mut parent = merged(count, &pairs);
    let blocked = conflicts(&mut parent, faces);
    if !blocked.is_empty() {
        pairs.retain(|(a, b)| {
            [a.from, a.to, b.from, b.to]
                .iter()
                .all(|v| !blocked.contains(v))
        });
        if pairs.is_empty() {
            return false;
        }
        parent = merged(count, &pairs);
    }
    // The kept halfedge becomes the representative of the opposite
    // face of the removed halfedge (:655-671). Store its target first.
    for (_, removed) in pairs {
        let f = &mut faces[removed.face];
        let i = f
            .iter()
            .position(|&v| v == removed.from)
            .expect("incident corner");
        f.rotate_left(i);
    }
    for v in faces.iter_mut().flatten() {
        *v = find(&mut parent, *v);
    }
    true
}
