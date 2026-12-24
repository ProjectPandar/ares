//! `PMP::remove_degenerate_faces` for the adapted patch mesh
//! (`repair_degeneracies.h:2018-2825`).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::geom;
use super::mesh::{Mesh, NULL};

mod ops;
use ops::{collapse_component, flip_or_remove};

pub(super) fn remove_degenerate_faces(mesh: &mut Mesh) -> bool {
    let live = mesh.live_faces();
    let mut degenerate: BTreeSet<usize> = live
        .iter()
        .copied()
        .filter(|&f| geom::is_degenerate_face(mesh, f))
        .collect();
    if degenerate.is_empty() {
        return true;
    }
    if degenerate.len() == live.len() {
        mesh.clear_all();
        return true;
    }
    remove_border_faces(mesh, &mut degenerate);
    if !degenerate.is_empty() {
        process(mesh, &mut degenerate);
    }
    let _ = NULL;
    true
}

fn remove_border_faces(mesh: &mut Mesh, candidates: &mut BTreeSet<usize>) {
    let on_border = |mesh: &Mesh, f: usize| {
        mesh.face_halfedges(f)
            .into_iter()
            .any(|h| mesh.is_border(h) || mesh.is_border(h ^ 1))
    };
    let mut queue: BTreeSet<usize> = candidates
        .iter()
        .copied()
        .filter(|&f| on_border(mesh, f))
        .collect();
    while let Some(face) = queue.pop_first() {
        candidates.remove(&face);
        let h = mesh.face_anchor(face);
        let mut cur = h;
        for _ in 0..3 {
            let other = mesh.face(cur ^ 1);
            if other != NULL && candidates.contains(&other) {
                queue.insert(other);
            }
            cur = mesh.next(cur);
        }
        let h = mesh.face_anchor(face);
        mesh.remove_face(h);
    }
}

pub(super) fn point_cmp(a: [f64; 3], b: [f64; 3]) -> Ordering {
    for k in 0..3 {
        match a[k].partial_cmp(&b[k]).unwrap_or(Ordering::Equal) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    Ordering::Equal
}

pub(super) fn sorted_points(points: &mut [[f64; 3]]) {
    points.sort_by(|a, b| point_cmp(*a, *b));
}

fn process(mesh: &mut Mesh, degenerate: &mut BTreeSet<usize>) {
    while let Some(&fd) = degenerate.iter().next() {
        let anchor = mesh.face_anchor(fd);
        let connected = mesh.around_face(anchor).into_iter().any(|h| {
            let adjacent = mesh.face(h ^ 1);
            adjacent != NULL && degenerate.contains(&adjacent)
        });
        if connected {
            collapse_component(mesh, degenerate, fd);
        } else {
            degenerate.remove(&fd);
            flip_or_remove(mesh, fd);
        }
    }
}
