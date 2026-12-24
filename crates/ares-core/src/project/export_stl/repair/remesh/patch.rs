//! Hole patch construction, adaptation and validation
//! (`repair_self_intersections.h:930-1280`).
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::super::{Failure, cubic, dt3};
use super::geom::{self, Point};
use super::mesh::{Mesh, NULL};
use super::projector::Projector;
use super::refine::refine;
use super::replace::order_border_halfedge_range;
use super::validate::{check_patch_compatibility, check_patch_sanity};

#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct PointKey(pub(super) Point);

impl Eq for PointKey {}
impl PartialOrd for PointKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for PointKey {
    fn cmp(&self, other: &Self) -> Ordering {
        for k in 0..3 {
            match self.0[k]
                .partial_cmp(&other.0[k])
                .unwrap_or(Ordering::Equal)
            {
                Ordering::Equal => {}
                order => return order,
            }
        }
        Ordering::Equal
    }
}

pub(super) struct Patch {
    pub(super) faces: Vec<Vec<Point>>,
    pub(super) border_vertices: Vec<usize>,
    pub(super) interior_vertices: BTreeSet<usize>,
    pub(super) interior_edges: BTreeMap<usize, usize>,
}

impl Patch {
    pub(super) fn new() -> Self {
        Self {
            faces: Vec::new(),
            border_vertices: Vec::new(),
            interior_vertices: BTreeSet::new(),
            interior_edges: BTreeMap::new(),
        }
    }
}

pub(super) struct Hole {
    pub(super) points: Vec<Point>,
    pub(super) thirds: Vec<Point>,
    pub(super) border_hedges: Vec<usize>,
}

fn strip_closed(points: &[Point], third: &[Point]) -> (Vec<Point>, Vec<Point>) {
    if points.len() > 1 && points.first() == points.last() {
        (
            points[..points.len() - 1].to_vec(),
            third[..third.len().min(points.len() - 1)].to_vec(),
        )
    } else {
        (points.to_vec(), third.to_vec())
    }
}

/// `construct_hole_patch` (`repair_self_intersections.h:1004-1047`).
pub(super) fn construct_hole_patch(
    hole_points: &[Point],
    third_points: &[Point],
) -> Result<Option<Vec<[usize; 3]>>, Failure> {
    let mut patch = if hole_points.len() > 3 {
        let (p, q) = strip_closed(hole_points, third_points);
        match dt3::polyline_patch(&p, &q, &[])? {
            Some(patch) => patch,
            None => cubic::polyline_fill(&p, &q, &[]).unwrap_or_default(),
        }
    } else {
        vec![[0, 1, 2]]
    };
    if patch.is_empty() && hole_points.len() > 3 {
        let (p, q) = strip_closed(hole_points, third_points);
        patch = cubic::polyline_fill(&p, &q, &[]).unwrap_or_default();
    }
    Ok((!patch.is_empty()).then_some(patch))
}

pub(super) fn artificial_third_point(mesh: &Mesh, h: usize) -> Point {
    let p1 = mesh.points[mesh.source(h)];
    let p2 = mesh.points[mesh.target(h)];
    let opp_p = mesh.points[mesh.target(mesh.next(h))];
    let dist = 0.5 * 3.0f64.sqrt() * geom::squared_distance(p1, p2).sqrt();
    let ve1 = geom::sub(p2, p1);
    let ve2 = geom::sub(opp_p, p1);
    let e1e2_sp = geom::dot(ve1, ve2);
    let mut orthogonalized = geom::add(ve2, geom::scale(ve1, -e1e2_sp));
    let norm = geom::dot(orthogonalized, orthogonalized).sqrt();
    if norm != 0.0 {
        orthogonalized = geom::scale(orthogonalized, 1.0 / norm);
    }
    let mid = [
        (p1[0] + p2[0]) / 2.0,
        (p1[1] + p2[1]) / 2.0,
        (p1[2] + p2[2]) / 2.0,
    ];
    geom::add(mid, geom::scale(orthogonalized, -dist))
}

/// `adapt_patch` (`repair_self_intersections.h:1077-1180`).
pub(super) fn adapt_patch(point_patch: &mut Vec<Vec<Point>>, projector: &Projector) -> bool {
    let mut soup_points: Vec<Point> = Vec::new();
    let mut point_ids: BTreeMap<PointKey, usize> = BTreeMap::new();
    let mut soup_faces: Vec<[usize; 3]> = Vec::with_capacity(point_patch.len());
    for face in point_patch.iter() {
        let mut ids = [0usize; 3];
        for i in 0..3 {
            let key = PointKey(face[i]);
            let id = match point_ids.get(&key) {
                Some(&id) => id,
                None => {
                    let id = soup_points.len();
                    soup_points.push(face[i]);
                    point_ids.insert(key, id);
                    id
                }
            };
            ids[i] = id;
        }
        soup_faces.push(ids);
    }
    let mut local = Mesh::new();
    for &p in &soup_points {
        let v = local.add_vertex();
        local.points[v] = p;
    }
    for face in &soup_faces {
        local.add_face(face);
    }
    let faces: Vec<usize> = local.live_faces();
    let has_si = super::intersect::does_self_intersect(&local, &faces);
    let border_hedges: Vec<usize> = (0..2 * local.num_edges())
        .filter(|&h| !local.is_removed_edge(h) && local.is_border(h))
        .collect();
    let new_vertices = refine(&mut local, &faces);
    for v in new_vertices {
        let query = local.points[v];
        local.points[v] = projector.closest_point(query);
    }
    for &h in &border_hedges {
        let f = local.face(h ^ 1);
        if f != NULL && is_degenerate_face(&local, f) {
            return !has_si;
        }
    }
    if !super::degenerate::remove_degenerate_faces(&mut local) {
        return !has_si;
    }
    let live = local.live_faces();
    if super::intersect::does_self_intersect(&local, &live) {
        return !has_si;
    }
    point_patch.clear();
    for f in live {
        let h = local.halfedge(f);
        point_patch.push(vec![
            local.points[local.target(h)],
            local.points[local.target(local.next(h))],
            local.points[local.source(h)],
        ]);
    }
    true
}

fn is_degenerate_face(mesh: &Mesh, f: usize) -> bool {
    geom::is_degenerate_face(mesh, f)
}

/// `check_patch_compatibility` (`repair_self_intersections.h:878-940`).
/// `construct_manifold_hole_patch` (`repair_self_intersections.h:1185-1235`).
fn construct_manifold_hole_patch(
    patch: &mut Patch,
    hole: &Hole,
    projector: &Projector,
    mesh: &Mesh,
) -> Result<bool, Failure> {
    let hole_faces = construct_hole_patch(&hole.points, &hole.thirds)?;
    let mut local_point_patch: Vec<Vec<Point>> = Vec::new();
    if let Some(hole_faces) = hole_faces {
        local_point_patch.reserve(hole_faces.len());
        for face in hole_faces {
            local_point_patch.push(vec![
                hole.points[face[0]],
                hole.points[face[1]],
                hole.points[face[2]],
            ]);
        }
    }
    if !adapt_patch(&mut local_point_patch, projector) {
        return Ok(false);
    }
    if !check_patch_compatibility(
        &local_point_patch,
        &patch.border_vertices,
        &hole.border_hedges,
        &patch.interior_edges,
        mesh,
    ) {
        return Ok(false);
    }
    patch.faces.extend(local_point_patch);
    Ok(check_patch_sanity(&patch.faces, mesh))
}

pub(super) fn construct_tentative_hole_patch_with_border(
    patch: &mut Patch,
    hole: &Hole,
    cc_faces: &BTreeSet<usize>,
    projector: &Projector,
    mesh: &Mesh,
) -> Result<bool, Failure> {
    for &f in cc_faces {
        for h in mesh.around_face(mesh.halfedge(f)) {
            if mesh.vertex_halfedge(mesh.target(h)) == h {
                patch.interior_vertices.insert(mesh.target(h));
            }
            let slot = h >> 1;
            patch.interior_edges.entry(slot).or_insert(h);
        }
    }
    for &h in &hole.border_hedges {
        patch.interior_vertices.remove(&mesh.target(h));
        patch.interior_edges.remove(&(h >> 1));
    }
    construct_manifold_hole_patch(patch, hole, projector, mesh)
}

/// `construct_tentative_hole_patch` (`repair_self_intersections.h:1283-1330`).
pub(super) fn construct_tentative_hole_patch(
    patch: &mut Patch,
    border_hedges: &[usize],
    cc_faces: &BTreeSet<usize>,
    projector: &Projector,
    mesh: &Mesh,
) -> Result<bool, Failure> {
    let mut hole = Hole {
        points: Vec::with_capacity(border_hedges.len()),
        thirds: Vec::with_capacity(border_hedges.len()),
        border_hedges: border_hedges.to_vec(),
    };
    for &h in border_hedges {
        let v = mesh.source(h);
        hole.points.push(mesh.points[v]);
        patch.border_vertices.push(v);
        if mesh.is_border(h ^ 1) {
            hole.thirds.push(artificial_third_point(mesh, h));
        } else {
            hole.thirds.push(mesh.points[mesh.target(mesh.next(h ^ 1))]);
        }
    }
    construct_tentative_hole_patch_with_border(patch, &hole, cc_faces, projector, mesh)
}

fn classify_sub_border(
    h: usize,
    sub_cc_faces: &BTreeSet<usize>,
    cc_faces: &BTreeSet<usize>,
    mesh: &Mesh,
) -> (bool, bool) {
    let opp_f = mesh.face(h ^ 1);
    let border = mesh.is_border(h ^ 1);
    if !border && sub_cc_faces.contains(&opp_f) {
        return (false, false);
    }
    (true, !border && cc_faces.contains(&opp_f))
}

fn sub_hole_borders(
    sub_cc_faces: &BTreeSet<usize>,
    cc_faces: &BTreeSet<usize>,
    mesh: &Mesh,
) -> (Vec<usize>, BTreeSet<usize>) {
    let mut border_hedges = Vec::new();
    let mut internal_hedges = BTreeSet::new();
    for &fd in sub_cc_faces {
        for h in mesh.around_face(mesh.halfedge(fd)) {
            let (border, internal) = classify_sub_border(h, sub_cc_faces, cc_faces, mesh);
            if border {
                border_hedges.push(h);
            }
            if internal {
                internal_hedges.insert(h);
            }
        }
    }
    (border_hedges, internal_hedges)
}

/// `construct_tentative_sub_hole_patch`
/// (`repair_self_intersections.h:1334-1420`).
pub(super) fn construct_tentative_sub_hole_patch(
    patch: &mut Patch,
    sub_cc_faces: &BTreeSet<usize>,
    cc_faces: &BTreeSet<usize>,
    projector: &Projector,
    mesh: &Mesh,
) -> Result<bool, Failure> {
    let (mut border_hedges, internal_hedges) = sub_hole_borders(sub_cc_faces, cc_faces, mesh);
    if !order_border_halfedge_range(mesh, &mut border_hedges) {
        return Ok(false);
    }
    if !super::replace::is_simple_3(mesh, &border_hedges) {
        return Ok(false);
    }
    let mut hole = Hole {
        points: Vec::with_capacity(border_hedges.len()),
        thirds: Vec::with_capacity(border_hedges.len()),
        border_hedges: border_hedges.clone(),
    };
    for &h in &border_hedges {
        let v = mesh.source(h);
        hole.points.push(mesh.points[v]);
        patch.border_vertices.push(v);
        if !internal_hedges.contains(&h) && !mesh.is_border(h ^ 1) {
            hole.thirds.push(mesh.points[mesh.target(mesh.next(h ^ 1))]);
        } else {
            hole.thirds.push(artificial_third_point(mesh, h));
        }
    }
    construct_tentative_hole_patch_with_border(patch, &hole, sub_cc_faces, projector, mesh)
}
