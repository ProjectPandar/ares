//! The last resort of `remove_degenerate_edges`
//! (`repair_degeneracies.h:1674-1945`): replace the faces around both ends
//! of an edge with a star around one vertex.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{Mesh, find, is_degenerate_face, is_disk, union};
use super::{Work, is_null};

/// `false` when the faces around the edge of `h` do not extend to a disk.
pub(super) fn replace(work: &mut Work, mesh: &mut Mesh, h: usize) -> bool {
    let center = mesh.point(mesh.source(h));
    let mut marked: BTreeSet<usize> = [h, h ^ 1]
        .into_iter()
        .flat_map(|h| mesh.around_target(h))
        .filter(|&h| !mesh.is_border(h))
        .map(|h| mesh.face(h))
        .collect();
    let mut border = outline(mesh, &marked);
    if border.is_empty() || !mark_small_parts(mesh, &mut marked, &border) || !is_disk(mesh, &marked)
    {
        return false;
    }
    border.retain(|&h| !marked.contains(&mesh.face(h ^ 1)));
    let start = border[0];
    let mut links = Vec::new();
    let mut current = start;
    loop {
        let previous = current;
        current = mesh.next(current);
        while marked.contains(&mesh.face(current ^ 1)) {
            current = mesh.next(current ^ 1);
        }
        links.push((previous, current));
        if current == start {
            break;
        }
    }
    remove_faces(work, mesh, marked, &border);
    let face = mesh.add_face_slot();
    for (h, next) in links {
        mesh.set_face(h, face);
        mesh.set_next(h, next);
        mesh.set_vertex_halfedge_of_target(h);
    }
    mesh.set_face_anchor(face, start);
    let hub = mesh.add_center_vertex(start);
    mesh.set_point(mesh.target(hub), center);
    for h in mesh.around_target(hub) {
        if is_null(mesh, h) {
            work.add(h);
        }
        if is_degenerate_face(mesh, mesh.face(h)) {
            work.faces.insert(mesh.face(h));
        }
    }
    true
}

/// The halfedges of the marked faces with no marked face behind, in order.
fn outline(mesh: &Mesh, marked: &BTreeSet<usize>) -> Vec<usize> {
    let sides = marked.iter().flat_map(|&f| mesh.face_halfedges(f));
    let mut border: Vec<usize> = sides
        .filter(|&h| !marked.contains(&mesh.face(h ^ 1)))
        .collect();
    border.sort_unstable();
    border
}

fn remove_faces(work: &mut Work, mesh: &mut Mesh, marked: BTreeSet<usize>, border: &[usize]) {
    let kept: BTreeSet<usize> = border.iter().map(|&h| mesh.target(h)).collect();
    let mut edges = BTreeSet::new();
    let mut vertices = BTreeSet::new();
    for f in marked {
        for h in mesh.face_halfedges(f) {
            if border.binary_search(&h).is_err() {
                edges.insert(h >> 1);
            }
            if !kept.contains(&mesh.target(h)) {
                vertices.insert(mesh.target(h));
            }
        }
        mesh.remove_face_slot(f);
        work.faces.remove(&f);
    }
    for v in vertices {
        mesh.remove_vertex(v);
    }
    for e in edges {
        work.forget(2 * e);
        mesh.remove_edge(2 * e);
    }
}

/// Several parts outside mean that the marked faces pinch at a vertex. Mark
/// every part but the last one whose faces are all visited, one face of each
/// part at a time. `false` when a part has no faces.
fn mark_small_parts(mesh: &Mesh, marked: &mut BTreeSet<usize>, border: &[usize]) -> bool {
    let mut parents: Vec<usize> = (0..border.len()).collect();
    for (i, &h) in border.iter().enumerate() {
        let mut candidate = mesh.prev(h ^ 1);
        while !marked.contains(&mesh.face(candidate ^ 1)) {
            candidate = mesh.prev(candidate ^ 1);
        }
        let other = border.binary_search(&(candidate ^ 1));
        union(&mut parents, i, other.expect("outline halfedge"));
    }
    let count = (0..border.len()).filter(|&i| parents[i] == i).count();
    if count == 1 {
        return true;
    }
    let mut index = BTreeMap::new();
    let mut stacks = vec![Vec::new(); count];
    let mut faces = vec![BTreeSet::new(); count];
    for (i, &h) in border.iter().enumerate() {
        let outer = h ^ 1;
        if !mesh.is_border(outer) {
            let next = index.len();
            let part = *index.entry(find(&mut parents, i)).or_insert(next);
            stacks[part].extend([mesh.prev(outer), mesh.next(outer)]);
            faces[part].insert(mesh.face(outer));
        }
    }
    if index.len() != count {
        return false;
    }
    let mut finished = vec![false; count];
    let mut part = 0;
    loop {
        while let Some(h) = stacks[part].pop() {
            let outer = h ^ 1;
            let face = mesh.face(outer);
            if !mesh.is_border(outer) && !marked.contains(&face) && faces[part].insert(face) {
                stacks[part].extend([mesh.next(outer), mesh.prev(outer)]);
                break;
            }
        }
        finished[part] = stacks[part].is_empty();
        if finished.iter().filter(|&&done| !done).count() == 1 {
            break;
        }
        part = (part + 1) % count;
        while finished[part] {
            part = (part + 1) % count;
        }
    }
    let done = faces.into_iter().zip(finished).filter(|&(_, done)| done);
    marked.extend(done.flat_map(|(faces, _)| faces));
    true
}
