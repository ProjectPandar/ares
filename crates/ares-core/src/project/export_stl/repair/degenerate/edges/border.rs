//! `remove_a_border_edge` (`repair_degeneracies.h:1167-1405`).

use std::collections::BTreeSet;

use super::super::{Mesh, is_disk};
use super::Work;

/// Collapse the border edge of `h`, whose face is known, together with the
/// part that hangs on it. `false` when that part is no disk of its own.
pub(super) fn remove(work: &mut Work, mesh: &mut Mesh, h: usize) -> bool {
    let Some((marked, hk1, hk2)) = part_behind(mesh, h) else {
        return false;
    };
    if !is_disk(mesh, &marked) || (mesh.is_border(hk1) && mesh.is_border(hk2)) {
        return false;
    }
    let mut edges = BTreeSet::new();
    let mut vertices = BTreeSet::new();
    for h in marked.iter().flat_map(|&f| mesh.face_halfedges(f)) {
        edges.insert(h >> 1);
        vertices.insert(mesh.target(h));
    }
    // The edge of hk1 takes the place of the one of hk2.
    let kept = mesh.source(hk1);
    let twin = hk1 ^ 1;
    let (before, after) = (mesh.prev(h ^ 1), mesh.next(h ^ 1));
    let (next, prev, face) = (mesh.next(hk2), mesh.prev(hk2), mesh.face(hk2));
    for incoming in mesh.around_target(hk2) {
        mesh.set_target(incoming, kept);
    }
    mesh.set_vertex_halfedge_for(kept, twin);
    mesh.set_vertex_halfedge_of_target(hk1);
    vertices.remove(&kept);
    vertices.remove(&mesh.target(hk1));
    edges.remove(&(hk1 >> 1));
    for v in vertices {
        mesh.remove_vertex(v);
    }
    for e in edges {
        work.forget(2 * e);
        mesh.remove_edge(2 * e);
    }
    for f in marked {
        work.faces.remove(&f);
        mesh.remove_face_slot(f);
    }
    mesh.set_face(twin, face);
    mesh.set_next(prev, twin);
    if hk2 == before {
        mesh.set_next(twin, after);
    } else {
        mesh.set_next(before, after);
        mesh.set_next(twin, next);
        mesh.set_face_anchor(face, twin);
    }
    true
}

/// The largest part between `h` and two edges that join its ends to one
/// vertex, and the outer halfedges of those edges.
fn part_behind(mesh: &Mesh, h: usize) -> Option<(BTreeSet<usize>, usize, usize)> {
    let mut common = BTreeSet::new();
    for hos in mesh.around_target(h ^ 1).into_iter().map(|h| h ^ 1) {
        for hot in mesh.around_target(h) {
            if mesh.target(hos) == mesh.source(hot) {
                common.extend([hot >> 1, hos >> 1]);
            }
        }
    }
    let mut marked = BTreeSet::from([mesh.face(h)]);
    let mut queue = vec![mesh.next(h) ^ 1, mesh.prev(h) ^ 1];
    loop {
        let mut bounds = Vec::new();
        while let Some(back) = queue.pop() {
            if common.contains(&(back >> 1)) {
                bounds.push(back);
            } else if !mesh.is_border(back) && marked.insert(mesh.face(back)) {
                let sides = [mesh.next(back) ^ 1, mesh.prev(back) ^ 1];
                let inside = sides.iter().all(|&side| !mesh.is_border(side));
                queue.extend(inside.then_some(sides)?);
            }
        }
        // CGAL only asserts that there are two.
        let &[a, b, ..] = bounds.as_slice() else {
            return None;
        };
        common.remove(&(a >> 1));
        common.remove(&(b >> 1));
        queue.extend(
            [a, b]
                .into_iter()
                .filter(|&h| common.is_empty() || !mesh.is_border(h)),
        );
        if common.is_empty() {
            break;
        }
    }
    let (hk1, hk2) = (queue[0], queue[1]);
    Some(if mesh.target(hk1) == mesh.source(hk2) {
        (marked, hk1, hk2)
    } else {
        (marked, hk2, hk1)
    })
}
