//! CGAL `PMP::remove_degenerate_faces` for the repair mesh
//! (`MeshRepair.cpp:1061,1066`): collinear or repeated-vertex faces on
//! a border are dropped, an all-degenerate mesh is cleared, and an
//! isolated interior degenerate face is flipped across its longest edge.

use std::collections::HashMap;

use super::{Face, Vertex, cross, minus};

type Edge = (usize, usize);

fn key(a: usize, b: usize) -> Edge {
    (a.min(b), a.max(b))
}

fn edges(face: Face) -> [Edge; 3] {
    [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])]
}

fn degenerate(vertices: &[Vertex], [a, b, c]: Face) -> bool {
    if a == b || b == c || a == c {
        return true;
    }
    let [p, q, r] = [a, b, c].map(|i| vertices[i].map(f64::from));
    cross(minus(q, p), minus(r, p)) == [0.0; 3]
}

fn uses(live: &[Option<Face>]) -> HashMap<Edge, usize> {
    let mut counts = HashMap::new();
    for face in live.iter().flatten() {
        for (a, b) in edges(*face) {
            *counts.entry(key(a, b)).or_insert(0) += 1;
        }
    }
    counts
}

fn opposite(live: &[Option<Face>], slot: usize, from: usize, to: usize) -> Option<(usize, usize)> {
    for (other, face) in live.iter().enumerate() {
        if other == slot {
            continue;
        }
        let Some(face) = face else { continue };
        if let Some(corner) = (0..3).find(|&k| face[k] == to && face[(k + 1) % 3] == from) {
            return Some((other, corner));
        }
    }
    None
}

fn has_edge(live: &[Option<Face>], a: usize, b: usize) -> bool {
    live.iter().flatten().any(|&face| {
        edges(face)
            .iter()
            .any(|&(x, y)| (x == a && y == b) || (x == b && y == a))
    })
}

fn distance_sq(vertices: &[Vertex], a: usize, b: usize) -> f64 {
    let d = minus(vertices[b].map(f64::from), vertices[a].map(f64::from));
    d.iter().map(|x| x * x).sum()
}

/// Flip an isolated interior degenerate face across its longest edge.
/// Connected components of degenerate faces stay in place here; CGAL's
/// collapsible strip removal and degree-three cap collapse are deferred.
fn flip_interior(vertices: &[Vertex], live: &mut [Option<Face>], slot: usize) -> bool {
    let face = live[slot].expect("live face");
    let mut adj = [None; 3];
    for (k, (a, b)) in edges(face).into_iter().enumerate() {
        let Some(found) = opposite(live, slot, a, b) else {
            return false;
        };
        let Some(other) = live[found.0] else {
            return false;
        };
        if degenerate(vertices, other) {
            return false;
        }
        adj[k] = Some(found);
    }
    let d12 = distance_sq(vertices, face[0], face[1]);
    let d23 = distance_sq(vertices, face[1], face[2]);
    let d31 = distance_sq(vertices, face[2], face[0]);
    // CGAL Compare_distance_3 ties pick p1p2, then p3p1, then p2p3
    // for face [p3, p1, p2], i.e. edge 1, then 0, then 2.
    let edge = if d23 >= d12 {
        if d23 >= d31 { 1 } else { 2 }
    } else if d12 >= d31 {
        0
    } else {
        2
    };
    let (u, v, w) = (face[edge], face[(edge + 1) % 3], face[(edge + 2) % 3]);
    let (other, corner) = adj[edge].expect("all three neighbours present");
    let opposite_face = live[other].expect("live neighbour");
    let apex = opposite_face[(corner + 2) % 3];
    if has_edge(live, w, apex) {
        return false;
    }
    // Old cycles: fd is u -> v -> w -> u, neighbour is v -> u -> apex -> v.
    // Flip replaces the shared edge with w -> apex: (v, w, apex) and (w, u, apex).
    live[slot] = Some([v, w, apex]);
    live[other] = Some([w, u, apex]);
    true
}

/// Apply the removal in place. Returns the surviving old slot indices
/// so callers keeping a parallel face array can apply the same mask.
pub(super) fn remove(
    vertices: &[Vertex],
    faces: &mut Vec<Face>,
    provenance: &mut Vec<Vec<usize>>,
) -> Vec<usize> {
    if faces.is_empty() {
        provenance.clear();
        return Vec::new();
    }
    let old_len = faces.len();
    provenance.resize_with(old_len, Vec::new);
    let mut live: Vec<Option<Face>> = faces.iter().copied().map(Some).collect();
    if live
        .iter()
        .flatten()
        .all(|&face| degenerate(vertices, face))
    {
        faces.clear();
        provenance.clear();
        return Vec::new();
    }
    // Border degenerate faces are removed, then any interior degenerate
    // face they expose; a degenerate face is border when one of its
    // edges has a single use.
    loop {
        let counts = uses(&live);
        let mut removed = false;
        for face in live.iter_mut() {
            let Some(current) = *face else { continue };
            if !degenerate(vertices, current) {
                continue;
            }
            if edges(current)
                .iter()
                .any(|&(a, b)| counts.get(&key(a, b)).copied().unwrap_or(0) == 1)
            {
                *face = None;
                removed = true;
            }
        }
        if !removed {
            break;
        }
    }
    // Interior degenerate faces are only candidates as they stood after
    // border removal; CGAL does not insert faces made degenerate by a flip.
    let candidates: Vec<usize> = (0..live.len())
        .filter(|&slot| live[slot].is_some_and(|face| degenerate(vertices, face)))
        .collect();
    for slot in candidates {
        if live[slot].is_some_and(|face| degenerate(vertices, face)) {
            flip_interior(vertices, &mut live, slot);
        }
    }
    let keep: Vec<usize> = live
        .iter()
        .enumerate()
        .filter_map(|(slot, face)| face.map(|_| slot))
        .collect();
    let mut kept_provenance = Vec::with_capacity(keep.len());
    for &slot in &keep {
        kept_provenance.push(std::mem::take(&mut provenance[slot]));
    }
    *faces = keep
        .iter()
        .map(|&slot| live[slot].expect("kept slot is live"))
        .collect();
    *provenance = kept_provenance;
    keep
}
