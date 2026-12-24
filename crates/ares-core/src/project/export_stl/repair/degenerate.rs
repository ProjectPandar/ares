//! CGAL `PMP::remove_degenerate_faces` (`repair_degeneracies.h:2018-2835`),
//! called by `repair_unit` (`MeshRepair.cpp:1061,1066`) and for the patches
//! of the self-intersection remesher.
//!
//! The degree-3 vertices of a cap (`:2183-2216`) stay: CGAL compares the
//! optional halfedge of `is_border` with a null one, which is never equal.

mod edges;
mod strip;

use std::collections::BTreeSet;

use super::remesh::{
    mesh::{Mesh, NULL},
    selection::euler_characteristic_of_selection,
};
use super::self_intersection::exact_distance::exact_collinear_f64;
use super::{Face, find, union};

pub(super) fn any(vertices: &[[f64; 3]], faces: &[Face]) -> bool {
    faces.iter().any(|face| {
        let [a, b, c] = face.map(|v| vertices[v]);
        exact_collinear_f64(a, b, c)
    })
}

/// Returns `false` when an edge of length 0 is left.
pub(super) fn remove(mesh: &mut Mesh) -> bool {
    let live = mesh.live_faces();
    let is_degenerate = |&f: &usize| is_degenerate_face(mesh, f);
    let mut degenerate: BTreeSet<usize> = live.iter().copied().filter(is_degenerate).collect();
    if degenerate.is_empty() {
        return true;
    }
    if degenerate.len() == live.len() {
        mesh.clear_all();
        return true;
    }
    let mut range = edges::EdgeSet::new();
    for h in degenerate.iter().flat_map(|&f| mesh.face_halfedges(f)) {
        range.entry(h >> 1).or_insert(h);
    }
    let all_removed = edges::remove(mesh, range, &mut degenerate);
    remove_border_faces(mesh, &mut degenerate);
    if !all_removed {
        let null_edge = |f| {
            mesh.face_halfedges(f)
                .iter()
                .any(|&h| edges::is_null(mesh, h))
        };
        degenerate.retain(|&f| !null_edge(f));
    }
    strip::process(mesh, &mut degenerate);
    all_removed
}

fn is_degenerate_face(mesh: &Mesh, f: usize) -> bool {
    let [a, b, c] = mesh.face_vertices(f).map(|v| mesh.point(v));
    exact_collinear_f64(a, b, c)
}

/// `is_selection_a_topological_disk` (`selection.h:1149-1153`).
fn is_disk(mesh: &Mesh, faces: &BTreeSet<usize>) -> bool {
    euler_characteristic_of_selection(faces, mesh) == 1
}

/// Remove the degenerate faces on a border, then those they expose (`:2116-2163`).
fn remove_border_faces(mesh: &mut Mesh, degenerate: &mut BTreeSet<usize>) {
    let on_border = |&f: &usize| {
        mesh.face_halfedges(f)
            .iter()
            .any(|&h| mesh.is_border(h ^ 1))
    };
    let mut queue: BTreeSet<usize> = degenerate.iter().copied().filter(on_border).collect();
    while let Some(face) = queue.pop_first() {
        let sides = mesh.face_halfedges(face);
        for h in sides.map(|h| h ^ 1) {
            if !mesh.is_border(h) && is_degenerate_face(mesh, mesh.face(h)) {
                queue.insert(mesh.face(h));
            }
        }
        degenerate.remove(&face);
        let start = sides.into_iter().find(|&h| mesh.is_border(h ^ 1));
        mesh.remove_face(start.expect("border face"));
    }
}
