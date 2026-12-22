//! CGAL `PMP::remove_degenerate_faces` for the repair mesh
//! (`MeshRepair.cpp:1061,1066`): collinear or repeated-vertex faces on
//! a border are dropped, an all-degenerate mesh is cleared, an
//! isolated interior degenerate face is flipped across its longest
//! edge, and connected degenerate strips are collapsed
//! (`repair_degeneracies.h:2018-2825`).

mod euler;
mod mesh;
mod strip;

use std::collections::{BTreeSet, HashMap};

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

/// Whether removed or split faces changed the surviving face sequence.
pub(super) fn remapped(keep: &[usize], len: usize) -> bool {
    keep.len() != len
        || keep
            .iter()
            .enumerate()
            .any(|(index, &source)| source != index)
}

/// Apply the removal in place. Returns each surviving face's source
/// slot so callers keeping a parallel face array can map it.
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
    // Repeated-vertex faces carry a null edge; upstream removes those
    // edges before the collinear loop. Drop any still present so the
    // halfedge mesh stays valid.
    for face in &mut live {
        if matches!(*face, Some([a, b, c]) if a == b || b == c || a == c) {
            *face = None;
        }
    }
    let mut mesh = mesh::Mesh::from_faces(vertices, &live);
    let mut candidates: BTreeSet<usize> = (0..live.len())
        .filter(|&slot| live[slot].is_some_and(|face| degenerate(vertices, face)))
        .collect();
    strip::process(&mut mesh, &mut candidates);
    let triples = mesh.triples();
    let mut kept = Vec::with_capacity(triples.len());
    let mut out_faces = Vec::with_capacity(triples.len());
    let mut kept_provenance = Vec::with_capacity(triples.len());
    for (slot, face, origin) in triples {
        kept.push(origin.unwrap_or(slot));
        out_faces.push(face);
        let group = origin.map_or_else(Vec::new, |source| provenance[source].clone());
        kept_provenance.push(group);
    }
    *faces = out_faces;
    *provenance = kept_provenance;
    kept
}
