//! Face selection helpers (`boost/graph/selection.h`).
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::geom::{self, Point};
use super::mesh::{Mesh, NULL};

/// `extract_selection_boundary` (`selection.h:32-62`).
fn boundary_halfedge(mesh: &Mesh, selected: &BTreeSet<usize>, h: usize) -> Option<usize> {
    let opp_hd = h ^ 1;
    let opp_fd = mesh.face(opp_hd);
    if opp_fd != NULL {
        return (!selected.contains(&opp_fd)).then_some(opp_hd);
    }
    let opp_hd = mesh.next(opp_hd) ^ 1;
    let f = mesh.face(opp_hd);
    (!selected.contains(&f)).then_some(opp_hd)
}

fn extract_selection_boundary(
    current: &[usize],
    mesh: &Mesh,
    selected: &BTreeSet<usize>,
) -> Vec<usize> {
    let mut out = Vec::new();
    for &fd in current {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            if let Some(opp_hd) = boundary_halfedge(mesh, selected, h) {
                out.push(opp_hd);
            }
        }
    }
    out
}

fn expand_from_boundary(
    mesh: &Mesh,
    selected: &BTreeSet<usize>,
    mut hd: usize,
    new_set: &mut BTreeSet<usize>,
) {
    let mut fd = mesh.face(hd);
    while !selected.contains(&fd) {
        new_set.insert(fd);
        hd = mesh.next(hd) ^ 1;
        fd = mesh.face(hd);
        if fd == NULL {
            break;
        }
    }
}

/// `expand_face_selection` (`selection.h:367-421`).
pub(super) fn expand_face_selection(
    selection: &BTreeSet<usize>,
    mesh: &Mesh,
    k: u32,
    selected: &mut BTreeSet<usize>,
) {
    let mut current: Vec<usize> = selection.iter().copied().collect();
    for _ in 0..k {
        let boundary = extract_selection_boundary(&current, mesh, selected);
        if boundary.is_empty() {
            break;
        }
        let mut new_set = BTreeSet::new();
        for hd in boundary {
            expand_from_boundary(mesh, selected, hd, &mut new_set);
        }
        let mut new_selection = Vec::new();
        for fd in new_set {
            new_selection.push(fd);
            selected.insert(fd);
        }
        current = new_selection;
    }
}

fn first_selected_halfedge(mesh: &Mesh, selected: &BTreeSet<usize>, mut hd: usize) -> usize {
    let start = hd;
    while mesh.is_border(hd) || !selected.contains(&mesh.face(hd)) {
        hd = mesh.next(hd) ^ 1;
        if hd == start {
            break;
        }
    }
    hd
}

fn advance_selected_around_vertex(
    mesh: &Mesh,
    selected: &BTreeSet<usize>,
    mut hd: usize,
) -> (usize, usize) {
    let start = hd;
    let mut next = mesh.next(hd) ^ 1;
    while mesh.is_border(next) || selected.contains(&mesh.face(next)) {
        hd = next;
        next = mesh.next(hd) ^ 1;
        if hd == start {
            break;
        }
    }
    (hd, next)
}

struct Traversal {
    next: usize,
    boundary: bool,
    faces: Vec<usize>,
}

fn traverse_unselected(
    mesh: &Mesh,
    selected: &BTreeSet<usize>,
    mut next_around_vertex: usize,
) -> Traversal {
    let mut faces = Vec::new();
    loop {
        faces.push(next_around_vertex);
        next_around_vertex = mesh.next(next_around_vertex) ^ 1;
        if mesh.is_border(next_around_vertex) {
            next_around_vertex = mesh.next(next_around_vertex) ^ 1;
            if !selected.contains(&mesh.face(next_around_vertex)) {
                return Traversal {
                    next: next_around_vertex,
                    boundary: true,
                    faces,
                };
            }
        }
        if selected.contains(&mesh.face(next_around_vertex)) {
            return Traversal {
                next: next_around_vertex,
                boundary: false,
                faces,
            };
        }
    }
}

fn next_after_selected_band(
    mesh: &Mesh,
    selected: &BTreeSet<usize>,
    start: usize,
    mut next: usize,
) -> usize {
    loop {
        if next == start {
            return next;
        }
        next = mesh.next(next) ^ 1;
        if !(mesh.is_border(next) || selected.contains(&mesh.face(next))) {
            return next;
        }
    }
}

/// `expand_face_selection_for_removal` (`selection.h:1032-1120`).
pub(super) fn expand_face_selection_for_removal(
    faces_to_be_deleted: &BTreeSet<usize>,
    mesh: &Mesh,
    selected: &mut BTreeSet<usize>,
) {
    let mut vertices_queue: BTreeSet<usize> = BTreeSet::new();
    for &fd in faces_to_be_deleted {
        let h = mesh.halfedge(fd);
        vertices_queue.insert(mesh.target(h));
        vertices_queue.insert(mesh.target(mesh.next(h)));
        vertices_queue.insert(mesh.target(mesh.prev(h)));
    }
    while let Some(vd) = vertices_queue.pop_first() {
        expand_removal_at_vertex(mesh, selected, &mut vertices_queue, vd);
    }
}

fn expand_removal_at_vertex(
    mesh: &Mesh,
    selected: &mut BTreeSet<usize>,
    vertices_queue: &mut BTreeSet<usize>,
    vd: usize,
) {
    let hd = mesh.halfedge_of_vertex(vd);
    if hd == NULL {
        return;
    }
    let hd = first_selected_halfedge(mesh, selected, hd);
    let (start, next_around_vertex) = advance_selected_around_vertex(mesh, selected, hd);
    if mesh.is_border(next_around_vertex) || selected.contains(&mesh.face(next_around_vertex)) {
        return;
    }
    let mut next = next_around_vertex;
    loop {
        let traversal = traverse_unselected(mesh, selected, next);
        next = traversal.next;
        if !traversal.boundary {
            next = next_after_selected_band(mesh, selected, start, next);
            if next == start {
                break;
            }
        }
        for f_hd in traversal.faces {
            selected.insert(mesh.face(f_hd));
            vertices_queue.insert(mesh.target(mesh.next(f_hd)));
            vertices_queue.insert(mesh.source(f_hd));
        }
    }
}

/// `euler_characteristic_of_selection` (`selection.h:1126-1145`).
pub(in super::super) fn euler_characteristic_of_selection(
    selection: &BTreeSet<usize>,
    mesh: &Mesh,
) -> i32 {
    let mut vertices = BTreeSet::new();
    let mut edges = BTreeSet::new();
    for &f in selection {
        for h in mesh.around_face(mesh.halfedge(f)) {
            vertices.insert(mesh.target(h));
            edges.insert(h >> 1);
        }
    }
    vertices.len() as i32 - edges.len() as i32 + selection.len() as i32
}

fn face_normal(mesh: &Mesh, f: usize) -> Point {
    if f == NULL {
        return [0.0; 3];
    }
    let h = mesh.halfedge(f);
    let p0 = mesh.points[mesh.source(h)];
    let p1 = mesh.points[mesh.target(h)];
    let p2 = mesh.points[mesh.target(mesh.next(h))];
    let n = geom::scale(geom::cross(geom::sub(p2, p1), geom::sub(p0, p1)), 0.5);
    let norm = geom::dot(n, n).sqrt();
    if norm != 0.0 {
        n.map(|value| value / norm)
    } else {
        n
    }
}

/// `constrain_edges` (`repair_self_intersections.h:384-466`).
pub(super) fn constrain_edges(
    faces: &BTreeSet<usize>,
    mesh: &Mesh,
    constrain_border_edges: bool,
    constrain_sharp_edges: bool,
    dihedral_angle: f64,
) -> BTreeMap<usize, bool> {
    let mut border: BTreeMap<usize, bool> = BTreeMap::new();
    let mut stored: BTreeMap<usize, usize> = BTreeMap::new();
    for &f in faces {
        for h in mesh.around_face(mesh.halfedge(f)) {
            let slot = h >> 1;
            stored.entry(slot).or_insert(h);
            if constrain_sharp_edges {
                let entry = border.entry(slot).or_insert(false);
                *entry = !*entry;
            } else {
                border.insert(slot, false);
            }
        }
    }
    let cos_angle = (dihedral_angle * std::f64::consts::PI / 180.0).cos();
    let mut out = BTreeMap::new();
    for (slot, mut flag) in border {
        if !constrain_border_edges {
            flag = false;
        }
        if constrain_sharp_edges && !flag {
            let h = stored[&slot];
            let f1 = mesh.face(h);
            let f2 = mesh.face(h ^ 1);
            let n1 = face_normal(mesh, f1);
            let n2 = face_normal(mesh, f2);
            if n1 != [0.0; 3] && n2 != [0.0; 3] {
                let c = geom::dot(n1, n2);
                flag = c <= cos_angle && c >= -cos_angle;
            }
        }
        out.insert(slot, flag);
    }
    out
}

/// `PMP::connected_component` with an edge constraint map.
pub(super) fn connected_component(
    seed: usize,
    mesh: &Mesh,
    constrained: &BTreeMap<usize, bool>,
) -> BTreeSet<usize> {
    let mut processed = BTreeSet::new();
    let mut stack = vec![seed];
    while let Some(f) = stack.pop() {
        if !processed.insert(f) {
            continue;
        }
        for h in mesh.around_face(mesh.halfedge(f)) {
            let flag = constrained.get(&(h >> 1)).copied().unwrap_or(false);
            let neighbor = mesh.face(h ^ 1);
            if !flag && neighbor != NULL {
                stack.push(neighbor);
            }
        }
    }
    processed
}

/// `PMP::connected_component` without constraints.
pub(super) fn _unused(_: VecDeque<usize>) {}
