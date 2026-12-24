//! Hole filling and constrained hole filling
//! (`repair_self_intersections.h:1425-1706`).
use std::collections::BTreeSet;

use super::super::Failure;
use super::mesh::{Mesh, NULL};
use super::patch::{
    Hole, Patch, artificial_third_point, construct_tentative_hole_patch,
    construct_tentative_hole_patch_with_border, construct_tentative_sub_hole_patch,
};
use super::projector::Projector;
use super::replace::{
    fill_hole_without_reuse, is_simple_3, order_border_halfedge_range,
    replace_faces_with_patch_range,
};
use super::selection::{connected_component, constrain_edges};
use super::validate::check_patch_sanity;

pub(super) struct RemeshContext<'a> {
    pub(super) working: &'a mut BTreeSet<usize>,
    pub(super) mesh: &'a mut Mesh,
    pub(super) dihedral_angle: f64,
    pub(super) projector: &'a Projector,
}

impl RemeshContext<'_> {
    pub(super) fn fill_hole_ex(
        &mut self,
        border_hedges: &[usize],
        cc_faces: &BTreeSet<usize>,
        reuse_faces: bool,
    ) -> Result<bool, Failure> {
        let mut patch = Patch::new();
        if !construct_tentative_hole_patch(
            &mut patch,
            border_hedges,
            cc_faces,
            self.projector,
            self.mesh,
        )? {
            return Ok(false);
        }
        for &f in cc_faces {
            self.working.remove(&f);
        }
        if reuse_faces {
            replace_faces_with_patch_range(cc_faces, &patch.faces, self.mesh, self.working);
        } else {
            fill_hole_without_reuse(
                &patch.border_vertices,
                cc_faces,
                &patch.faces,
                self.mesh,
                self.working,
            );
        }
        Ok(true)
    }

    pub(super) fn fill_hole(
        &mut self,
        border_hedges: &[usize],
        cc_faces: &BTreeSet<usize>,
    ) -> Result<bool, Failure> {
        self.fill_hole_ex(border_hedges, cc_faces, true)
    }

    pub(super) fn fill_hole_with_constraints(
        &mut self,
        border_hedges: &[usize],
        cc_faces: &BTreeSet<usize>,
    ) -> Result<bool, Failure> {
        let eif = constrain_edges(cc_faces, self.mesh, true, true, self.dihedral_angle);
        let mut visited_faces: BTreeSet<usize> = BTreeSet::new();
        let mut patch = Patch::new();
        for &f in cc_faces {
            if !visited_faces.insert(f) {
                continue;
            }
            let sub_cc = connected_component(f, self.mesh, &eif);
            visited_faces.extend(sub_cc.iter().copied());
            if !construct_tentative_sub_hole_patch(
                &mut patch,
                &sub_cc,
                cc_faces,
                self.projector,
                self.mesh,
            )? {
                return self.fill_hole(border_hedges, cc_faces);
            }
        }
        if !check_patch_sanity(&patch.faces, self.mesh) {
            return self.fill_hole(border_hedges, cc_faces);
        }
        for &f in cc_faces {
            self.working.remove(&f);
        }
        replace_faces_with_patch_range(cc_faces, &patch.faces, self.mesh, self.working);
        Ok(true)
    }

    pub(super) fn remove_self_intersections_with_hole_filling(
        &mut self,
        border_hedges: &mut [usize],
        cc_faces: &BTreeSet<usize>,
    ) -> Result<bool, Failure> {
        if !order_border_halfedge_range(self.mesh, border_hedges) {
            return Ok(false);
        }
        if !is_simple_3(self.mesh, border_hedges) {
            return Ok(false);
        }
        if self.fill_hole_with_constraints(border_hedges, cc_faces)? {
            return Ok(true);
        }
        self.fill_hole(border_hedges, cc_faces)
    }

    pub(super) fn handle_cc_with_complex_topology(
        &mut self,
        border_hedges: &mut [usize],
        cc_faces: &BTreeSet<usize>,
    ) -> Result<bool, Failure> {
        if !selection_valid(self.mesh, cc_faces) {
            return Ok(false);
        }
        let boundary_reps = boundary_cycles(self.mesh, cc_faces);
        if boundary_reps.len() == 1 {
            return self.remove_self_intersections_with_hole_filling(border_hedges, cc_faces);
        }
        let (incident, lengths, incident_count) =
            boundary_incidence(self.mesh, cc_faces, &boundary_reps);
        if incident_count == 0 {
            let longest = argmax_length(&lengths);
            let hedges = border_hedges_from(self.mesh, cc_faces, boundary_reps[longest]);
            return self.fill_hole_ex(&hedges, cc_faces, false);
        }
        let mut patch = Patch::new();
        for (hole_id, &rep) in boundary_reps.iter().enumerate() {
            if !incident[hole_id] {
                continue;
            }
            if !self.append_complex_hole(&mut patch, cc_faces, rep)? {
                return Ok(false);
            }
        }
        if !check_patch_sanity(&patch.faces, self.mesh) {
            return Ok(false);
        }
        for &f in cc_faces {
            self.working.remove(&f);
        }
        fill_hole_without_reuse(
            &patch.border_vertices,
            cc_faces,
            &patch.faces,
            self.mesh,
            self.working,
        );
        Ok(true)
    }

    fn append_complex_hole(
        &mut self,
        patch: &mut Patch,
        cc_faces: &BTreeSet<usize>,
        rep: usize,
    ) -> Result<bool, Failure> {
        let hedges = border_hedges_from(self.mesh, cc_faces, rep);
        let mut hole = Hole {
            points: Vec::with_capacity(hedges.len()),
            thirds: Vec::with_capacity(hedges.len()),
            border_hedges: hedges.clone(),
        };
        for &h in &hedges {
            let v = self.mesh.source(h);
            hole.points.push(self.mesh.points[v]);
            patch.border_vertices.push(v);
            if self.mesh.is_border(h ^ 1) {
                hole.thirds.push(artificial_third_point(self.mesh, h));
            } else {
                hole.thirds
                    .push(self.mesh.points[self.mesh.target(self.mesh.next(h ^ 1))]);
            }
        }
        construct_tentative_hole_patch_with_border(
            patch,
            &hole,
            cc_faces,
            self.projector,
            self.mesh,
        )
    }
}

fn boundary_incidence(
    mesh: &Mesh,
    cc_faces: &BTreeSet<usize>,
    boundary_reps: &[usize],
) -> (Vec<bool>, Vec<f64>, usize) {
    let mut incident = vec![false; boundary_reps.len()];
    let mut lengths = vec![0.0; boundary_reps.len()];
    let mut incident_count = 0usize;
    for (hole_id, &rep) in boundary_reps.iter().enumerate() {
        let (border_length, is_incident, counted) = scan_boundary(mesh, cc_faces, rep);
        incident[hole_id] = is_incident;
        lengths[hole_id] = border_length;
        incident_count += usize::from(counted);
    }
    (incident, lengths, incident_count)
}

fn argmax_length(lengths: &[f64]) -> usize {
    let mut best = 0usize;
    for (i, &len) in lengths.iter().enumerate() {
        if len > lengths[best] {
            best = i;
        }
    }
    best
}

fn scan_boundary(mesh: &Mesh, cc_faces: &BTreeSet<usize>, rep: usize) -> (f64, bool, bool) {
    let mut border_length = 0.0;
    let mut is_incident = false;
    let mut counted = false;
    let mut bh = rep;
    loop {
        border_length += geom_edge_length(mesh, bh);
        if !mesh.is_border(bh) {
            is_incident = true;
            if !counted {
                counted = true;
            }
        }
        bh = ffg_next(mesh, cc_faces, bh);
        if bh == rep {
            return (border_length, is_incident, counted);
        }
    }
}

fn border_hedges_from(mesh: &Mesh, cc_faces: &BTreeSet<usize>, rep: usize) -> Vec<usize> {
    let mut hedges = Vec::new();
    let mut bh = rep;
    loop {
        hedges.push(bh ^ 1);
        bh = ffg_prev(mesh, cc_faces, bh);
        if bh == rep {
            break;
        }
    }
    hedges
}

fn geom_edge_length(mesh: &Mesh, h: usize) -> f64 {
    let a = mesh.points[mesh.source(h)];
    let b = mesh.points[mesh.target(h)];
    super::geom::squared_distance(a, b).sqrt()
}

fn in_cc(mesh: &Mesh, cc_faces: &BTreeSet<usize>, h: usize) -> bool {
    if h == NULL {
        return false;
    }
    let f = mesh.face(h);
    if f != NULL && cc_faces.contains(&f) {
        return true;
    }
    let of = mesh.face(h ^ 1);
    of != NULL && cc_faces.contains(&of)
}

fn ffg_next(mesh: &Mesh, cc_faces: &BTreeSet<usize>, h: usize) -> usize {
    let next = mesh.next(h);
    if in_cc(mesh, cc_faces, next) {
        return next;
    }
    let mut candidate = next;
    loop {
        candidate = mesh.next(candidate ^ 1);
        if in_cc(mesh, cc_faces, candidate) {
            return candidate;
        }
    }
}

fn ffg_prev(mesh: &Mesh, cc_faces: &BTreeSet<usize>, h: usize) -> usize {
    let prev = mesh.prev(h);
    if in_cc(mesh, cc_faces, prev) {
        return prev;
    }
    let mut candidate = prev;
    loop {
        candidate = mesh.prev(candidate ^ 1);
        if in_cc(mesh, cc_faces, candidate) {
            return candidate;
        }
    }
}

fn selection_valid(mesh: &Mesh, cc_faces: &BTreeSet<usize>) -> bool {
    let mut vertices_visited = BTreeSet::new();
    let mut halfedges_handled = BTreeSet::new();
    for h in 0..mesh.num_edges() * 2 {
        if mesh.is_removed_edge(h) || !in_cc(mesh, cc_faces, h) {
            continue;
        }
        if !halfedges_handled.insert(h) {
            continue;
        }
        if !vertices_visited.insert(mesh.target(h)) {
            return false;
        }
        mark_umbrella(mesh, cc_faces, h, &mut halfedges_handled);
    }
    true
}

fn mark_umbrella(
    mesh: &Mesh,
    cc_faces: &BTreeSet<usize>,
    start: usize,
    handled: &mut BTreeSet<usize>,
) {
    let mut ihd = start;
    loop {
        handled.insert(ihd);
        loop {
            ihd = mesh.prev(ihd ^ 1);
            if in_cc(mesh, cc_faces, ihd) || ihd == start {
                break;
            }
        }
        if ihd == start {
            break;
        }
    }
}

fn boundary_cycles(mesh: &Mesh, cc_faces: &BTreeSet<usize>) -> Vec<usize> {
    let mut handled = BTreeSet::new();
    let mut reps = Vec::new();
    for h in 0..mesh.num_edges() * 2 {
        if mesh.is_removed_edge(h) || !in_cc(mesh, cc_faces, h) {
            continue;
        }
        let f = mesh.face(h);
        let is_border = f == NULL || !cc_faces.contains(&f);
        if is_border && handled.insert(h) {
            reps.push(h);
            mark_cycle(mesh, cc_faces, h, &mut handled);
        }
    }
    reps
}

fn mark_cycle(
    mesh: &Mesh,
    cc_faces: &BTreeSet<usize>,
    start: usize,
    handled: &mut BTreeSet<usize>,
) {
    let mut cur = start;
    loop {
        handled.insert(cur);
        cur = ffg_next(mesh, cc_faces, cur);
        if cur == start {
            break;
        }
    }
}
