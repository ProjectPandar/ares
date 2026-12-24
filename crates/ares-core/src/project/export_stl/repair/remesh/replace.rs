//! `replace_faces_with_patch(_without_reuse)` and border helpers from
//! `repair_self_intersections.h:87-344,700-760`.

use std::collections::{BTreeMap, BTreeSet};

use super::geom::{self, Point};
use super::mesh::{Mesh, NULL};
use super::patch::PointKey;

/// `order_border_halfedge_range` (`repair_self_intersections.h:700-725`).
pub(super) fn order_border_halfedge_range(mesh: &Mesh, hrange: &mut [usize]) -> bool {
    if hrange.len() < 3 {
        return true;
    }
    for i in 0..hrange.len() - 2 {
        let tgt = mesh.target(hrange[i]);
        let mut found = false;
        for j in i + 1..hrange.len() {
            if tgt == mesh.source(hrange[j]) {
                hrange.swap(i + 1, j);
                found = true;
                break;
            }
            if j == hrange.len() - 1 {
                return false;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

/// `is_simple_3` (`repair_self_intersections.h:740-787`).
pub(super) fn is_simple_3(mesh: &Mesh, hedges: &[usize]) -> bool {
    for i in 0..hedges.len() {
        let h = hedges[i];
        let (ap, aq) = (mesh.points[mesh.source(h)], mesh.points[mesh.target(h)]);
        let (alo, ahi) = (
            [ap[0].min(aq[0]), ap[1].min(aq[1]), ap[2].min(aq[2])],
            [ap[0].max(aq[0]), ap[1].max(aq[1]), ap[2].max(aq[2])],
        );
        for &g in hedges.iter().skip(i + 1) {
            if mesh.source(h) == mesh.target(g) || mesh.target(h) == mesh.source(g) {
                continue;
            }
            let (bp, bq) = (mesh.points[mesh.source(g)], mesh.points[mesh.target(g)]);
            let (blo, bhi) = (
                [bp[0].min(bq[0]), bp[1].min(bq[1]), bp[2].min(bq[2])],
                [bp[0].max(bq[0]), bp[1].max(bq[1]), bp[2].max(bq[2])],
            );
            if (0..3).all(|k| alo[k] <= bhi[k] && blo[k] <= ahi[k])
                && geom::segments_intersect(ap, aq, bp, bq)
            {
                return false;
            }
        }
    }
    true
}

/// `replace_faces_with_patch` with reuse (`repair_self_intersections.h:171-344`).
struct ReplaceInput<'a> {
    border_vertices: &'a [usize],
    interior_vertices: &'a BTreeSet<usize>,
    border_hedges: &'a [usize],
    interior_edges: &'a BTreeMap<usize, usize>,
    faces: &'a BTreeSet<usize>,
    patch: &'a [Vec<Point>],
    out: &'a mut BTreeSet<usize>,
}

fn replace_faces_with_patch(input: ReplaceInput<'_>, mesh: &mut Mesh) {
    let ReplaceInput {
        border_vertices,
        interior_vertices,
        border_hedges,
        interior_edges,
        faces,
        patch,
        out,
    } = input;
    let mut vertex_stack: Vec<usize> = interior_vertices.iter().copied().collect();
    let mut edge_stack: Vec<usize> = interior_edges.values().copied().collect();
    let mut face_stack: Vec<usize> = faces.iter().copied().collect();

    let mut point_to_vd: BTreeMap<PointKey, usize> = BTreeMap::new();
    for &v in border_vertices {
        point_to_vd.insert(PointKey(mesh.points[v]), v);
    }
    let mut patch_with_vertices = Vec::with_capacity(patch.len());
    for face in patch {
        let mut vface = Vec::with_capacity(face.len());
        for &p in face {
            let v = match point_to_vd.get(&PointKey(p)) {
                Some(&v) => v,
                None => {
                    let v = vertex_stack.pop().unwrap_or_else(|| mesh.add_vertex());
                    mesh.points[v] = p;
                    point_to_vd.insert(PointKey(p), v);
                    v
                }
            };
            vface.push(v);
        }
        patch_with_vertices.push(vface);
    }

    let mut halfedge_map: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for &h in border_hedges {
        let vs = mesh.source(h);
        let vt = mesh.target(h);
        halfedge_map.entry((vs, vt)).or_insert(h);
        mesh.set_halfedge_of_vertex(vt, h);
    }

    for vface in &patch_with_vertices {
        let f = face_stack.pop().unwrap_or_else(|| mesh.add_face_slot());
        out.insert(f);
        let n = vface.len();
        let mut hedges = Vec::with_capacity(n);
        for i in 0..n {
            let vi = vface[i];
            let vj = vface[(i + 1) % n];
            let h = match halfedge_map.get(&(vi, vj)).copied() {
                Some(h) if h != NULL => h,
                _ => {
                    let h = edge_stack.pop().unwrap_or_else(|| mesh.add_edge());
                    halfedge_map.insert((vi, vj), h);
                    halfedge_map.insert((vj, vi), h ^ 1);
                    h
                }
            };
            hedges.push(h);
        }
        for i in 0..n {
            mesh.set_next(hedges[i], hedges[(i + 1) % n]);
            mesh.set_face(hedges[i], f);
            mesh.set_target(hedges[i], vface[(i + 1) % n]);
            mesh.set_halfedge_of_vertex(vface[(i + 1) % n], hedges[i]);
        }
        mesh.set_halfedge_of_face(f, hedges[0]);
    }

    for v in vertex_stack {
        mesh.remove_vertex(v);
    }
    for h in edge_stack {
        mesh.remove_edge(h);
    }
    for f in face_stack {
        mesh.remove_face_slot(f);
    }
}

/// `replace_faces_with_patch(face_range, ...)` overload
/// (`repair_self_intersections.h:346-394`).
pub(super) fn replace_faces_with_patch_range(
    face_range: &BTreeSet<usize>,
    patch: &[Vec<Point>],
    mesh: &mut Mesh,
    out: &mut BTreeSet<usize>,
) {
    let mut border_vertices = Vec::new();
    let mut interior_vertices = BTreeSet::new();
    let mut border_hedges = Vec::new();
    let mut interior_edges = BTreeMap::new();
    for &fh in face_range {
        for h in mesh.around_face(mesh.halfedge(fh)) {
            let tv = mesh.target(h);
            if mesh.vertex_halfedge(tv) == h {
                interior_vertices.insert(tv);
            }
        }
    }
    for &fh in face_range {
        for h in mesh.around_face(mesh.halfedge(fh)) {
            let opp_h = h ^ 1;
            let opp_f = mesh.face(opp_h);
            if mesh.is_border(opp_h) || !face_range.contains(&opp_f) {
                let v = mesh.target(h);
                interior_vertices.remove(&v);
                border_hedges.push(h);
                border_vertices.push(v);
            } else {
                interior_edges.entry(h >> 1).or_insert(h);
            }
        }
    }
    replace_faces_with_patch(
        ReplaceInput {
            border_vertices: &border_vertices,
            interior_vertices: &interior_vertices,
            border_hedges: &border_hedges,
            interior_edges: &interior_edges,
            faces: face_range,
            patch,
            out,
        },
        mesh,
    );
}

/// `replace_faces_with_patch_without_reuse`
/// (`repair_self_intersections.h:87-170`).
pub(super) fn replace_faces_with_patch_without_reuse(
    border_vertices: &[usize],
    faces: &BTreeSet<usize>,
    patch: &[Vec<Point>],
    mesh: &mut Mesh,
    out: &mut BTreeSet<usize>,
) {
    let mut point_to_vd: BTreeMap<PointKey, usize> = BTreeMap::new();
    for &v in border_vertices {
        let mut kept_vertex = false;
        for h in mesh.around_vertex(v) {
            let f = mesh.face(h);
            if f != NULL && !faces.contains(&f) {
                kept_vertex = true;
                break;
            }
        }
        if kept_vertex {
            point_to_vd.insert(PointKey(mesh.points[v]), v);
        }
    }
    for &f in faces {
        let h = mesh.halfedge(f);
        mesh.remove_face(h);
    }
    for face in patch {
        let mut vface = Vec::with_capacity(face.len());
        for &p in face {
            let v = match point_to_vd.get(&PointKey(p)) {
                Some(&v) => v,
                None => {
                    let v = mesh.add_vertex();
                    mesh.points[v] = p;
                    point_to_vd.insert(PointKey(p), v);
                    v
                }
            };
            vface.push(v);
        }
        if !mesh.can_add_face(&vface) {
            return;
        }
        let f = mesh.add_face(&vface);
        if f == NULL {
            return;
        }
        out.insert(f);
    }
}

/// `fill_hole` without reuse (the multi-border complex path).
pub(super) fn fill_hole_without_reuse(
    border_vertices: &[usize],
    faces: &BTreeSet<usize>,
    patch: &[Vec<Point>],
    mesh: &mut Mesh,
    out: &mut BTreeSet<usize>,
) {
    replace_faces_with_patch_without_reuse(border_vertices, faces, patch, mesh, out);
}
