//! CGAL `remove_degenerate_faces` degree-3 cap removal
//! (`repair_degeneracies.h:2183-2216`).

use std::collections::BTreeSet;

use super::super::self_intersection::exact_distance::exact_collinear_f64;
use super::mesh::{Mesh, NULL};

fn face_degenerate(mesh: &Mesh, face: usize) -> bool {
    let Some(h) = mesh.face_anchor(face) else {
        return false;
    };
    let hs = mesh.around_face(h);
    let pts: Vec<_> = hs.iter().map(|&hd| mesh.point(mesh.target(hd))).collect();
    exact_collinear_f64(pts[0], pts[1], pts[2])
}

fn cap_vertex(mesh: &Mesh, face: usize) -> Option<usize> {
    let h = mesh.face_anchor(face)?;
    mesh.around_face(h).into_iter().find_map(|hd| {
        let v = mesh.target(hd);
        (mesh.degree(v) == 3 && !mesh.is_border_vertex(v)).then_some(v)
    })
}

fn remove_vertex(mesh: &mut Mesh, degenerate: &mut BTreeSet<usize>, v: usize) {
    let faces: Vec<_> = mesh
        .around_target_vertex(v)
        .into_iter()
        .map(|hd| mesh.face(hd))
        .filter(|&f| f != NULL)
        .collect();
    for f in faces {
        degenerate.remove(&f);
    }
    let f = mesh.remove_center_vertex(v);
    if f != NULL && face_degenerate(mesh, f) {
        degenerate.insert(f);
    }
}

pub(super) fn remove(mesh: &mut Mesh, degenerate: &mut BTreeSet<usize>) {
    loop {
        let vertices: BTreeSet<usize> = degenerate
            .iter()
            .filter_map(|&face| cap_vertex(mesh, face))
            .collect();
        if vertices.is_empty() {
            break;
        }
        for v in vertices {
            remove_vertex(mesh, degenerate, v);
        }
    }
}
