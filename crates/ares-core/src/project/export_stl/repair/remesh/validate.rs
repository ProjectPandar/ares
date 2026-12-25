use std::collections::{BTreeMap, BTreeSet};

use super::geom::Point;
use super::intersect::does_self_intersect;
use super::mesh::{Mesh, NULL};
use super::patch::PointKey;

/// `check_patch_compatibility` (`repair_self_intersections.h:857-932`). The
/// border vertices are those of this hole only.
pub(in super::super) fn check_patch_compatibility(
    patch: &[Vec<Point>],
    border_hedges: &[usize],
    interior_edges: &BTreeSet<usize>,
    mesh: &Mesh,
) -> bool {
    if patch.is_empty() {
        return false;
    }
    let mut point_to_vd: BTreeMap<PointKey, usize> = BTreeMap::new();
    for v in border_hedges.iter().map(|&h| mesh.source(h)) {
        point_to_vd.insert(PointKey(mesh.points[v]), v);
    }
    let border_set: BTreeSet<usize> = border_hedges.iter().copied().collect();
    for face in patch {
        for i in 0..3 {
            let p0 = PointKey(face[i]);
            let p1 = PointKey(face[(i + 1) % 3]);
            let (Some(&v0), Some(&v1)) = (point_to_vd.get(&p0), point_to_vd.get(&p1)) else {
                continue;
            };
            let h = mesh.find_halfedge(v0, v1);
            if h != NULL && !border_set.contains(&h) && !interior_edges.contains(&(h >> 1)) {
                return false;
            }
        }
    }
    true
}

/// `check_patch_sanity` (`repair_self_intersections.h:945-999`).
pub(in super::super) fn check_patch_sanity(patch: &[Vec<Point>], mesh: &Mesh) -> bool {
    let mut unique_faces: BTreeSet<[PointKey; 3]> = BTreeSet::new();
    let mut unique_edges: BTreeMap<[PointKey; 2], i32> = BTreeMap::new();
    for face in patch {
        let keys = [PointKey(face[0]), PointKey(face[1]), PointKey(face[2])];
        let mut sorted = keys;
        sorted.sort_unstable();
        if !unique_faces.insert(sorted) {
            return false;
        }
        for i in 0..3 {
            let a = keys[i];
            let b = keys[(i + 1) % 3];
            let edge = if a <= b { [a, b] } else { [b, a] };
            let count = unique_edges.entry(edge).or_insert(0);
            let old = *count;
            *count += 1;
            if old == 2 {
                return false;
            }
        }
    }
    let mut points: Vec<Point> = Vec::new();
    let mut ids: BTreeMap<PointKey, usize> = BTreeMap::new();
    let mut faces: Vec<[usize; 3]> = Vec::with_capacity(patch.len());
    for face in patch {
        let mut ps_f = [0usize; 3];
        for i in 0..3 {
            let key = PointKey(face[i]);
            let id = match ids.get(&key) {
                Some(&id) => id,
                None => {
                    let id = points.len();
                    points.push(face[i]);
                    ids.insert(key, id);
                    id
                }
            };
            ps_f[i] = id;
        }
        faces.push(ps_f);
    }
    if super::super::oriented_manifold(&faces).is_none() {
        return false;
    }
    let mut patch_mesh = Mesh::new();
    for &p in &points {
        let v = patch_mesh.add_vertex();
        patch_mesh.points[v] = p;
    }
    for face in &faces {
        patch_mesh.add_face(face);
    }
    let live = patch_mesh.live_faces();
    let _ = mesh;
    !does_self_intersect(&patch_mesh, &live)
}
