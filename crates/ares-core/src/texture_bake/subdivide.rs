//! `TextureBakeSubdivide.cpp`: graded global-marked-edge subdivision
//! (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup};
use super::math::{Vec3d, Vec3f, add_d, cast_f, norm_d, scale_d, squared_norm_d, sub_d};

pub const SUBDIVIDE_SAFETY_CAP: i32 = 16_000_000;
pub const SUBDIVIDE_SHARP_ANGLE_DEG: f64 = 30.0;
pub const SUBDIVIDE_MAX_ITERATIONS: i32 = 12;
pub const SUBDIVIDE_GRADE: f64 = 1.0;

#[derive(Clone, Debug, Default)]
pub struct VertStore {
    pub pos: Vec<Vec3d>,
    pub nrm: Vec<Vec3d>,
    pub wgt: Vec<f64>,
    pub canon: Vec<i32>,
}

impl VertStore {
    pub fn count(&self) -> usize {
        self.pos.len()
    }

    fn push(&mut self, p: Vec3d, n: Vec3d) -> i32 {
        let idx = self.pos.len() as i32;
        self.pos.push(p);
        self.nrm.push(n);
        idx
    }
}

#[derive(Clone, Debug, Default)]
pub struct IndexedMesh {
    pub verts: VertStore,
    pub indices: Vec<i32>,
    pos_canon_map: QuantizedPointMap,
    pub has_canon: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SubdivideResult {
    pub geometry: TriSoup,
    pub face_parent_id: Vec<i32>,
    pub safety_cap_hit: bool,
}

pub type SubdivideProgressFn<'a> = dyn FnMut(f64, usize, f64) -> bool + 'a;
pub type SubdivideWithinFn<'a> = dyn Fn(&Vec3d, f64) -> bool + 'a;

pub struct SubdivideRequest<'a, 'b> {
    pub max_edge_length: f64,
    pub face_excluded: &'a [u8],
    pub fast: bool,
    pub safety_cap: i32,
    pub on_progress: Option<&'a mut SubdivideProgressFn<'b>>,
    pub within: Option<&'a SubdivideWithinFn<'b>>,
}

impl Default for SubdivideRequest<'_, '_> {
    fn default() -> Self {
        Self {
            max_edge_length: 0.0,
            face_excluded: &[],
            fast: false,
            safety_cap: SUBDIVIDE_SAFETY_CAP,
            on_progress: None,
            within: None,
        }
    }
}

#[inline]
pub(super) fn edge_len_sq(v: &VertStore, a: i32, b: i32) -> f64 {
    squared_norm_d(sub_d(v.pos[a as usize], v.pos[b as usize]))
}

pub(super) fn normalize_store_normals(verts: &mut VertStore) {
    for n in &mut verts.nrm {
        let len = norm_d(*n);
        if len > 0.0 {
            *n = [n[0] / len, n[1] / len, n[2] / len];
        } else {
            *n = [0.0, 0.0, 1.0];
        }
    }
}

pub(super) fn get_midpoint(
    verts: &mut VertStore,
    cache: &mut QuantizedPointMap,
    a: i32,
    b: i32,
    pos_canon_map: Option<&mut QuantizedPointMap>,
) -> i32 {
    let lo = a.min(b);
    let hi = a.max(b);
    let cached = cache.get_key(i64::from(lo), i64::from(hi), 0);
    if cached != -1 {
        return cached;
    }
    let m = scale_d(add_d(verts.pos[a as usize], verts.pos[b as usize]), 0.5);
    let mut n = add_d(verts.nrm[a as usize], verts.nrm[b as usize]);
    let nl = norm_d(n);
    if nl > 0.0 {
        n = [n[0] / nl, n[1] / nl, n[2] / nl];
    } else {
        n = verts.nrm[a as usize];
    }
    let idx = verts.push(m, n);
    if !verts.wgt.is_empty() {
        let w = (verts.wgt[a as usize] + verts.wgt[b as usize]) * 0.5;
        verts.wgt.push(w);
    }
    if !verts.canon.is_empty()
        && let Some(map) = pos_canon_map
    {
        let mf: Vec3f = cast_f(m);
        let (canon, _) = map.get_or_insert(mf, idx);
        verts.canon.push(canon);
    }
    cache.get_or_insert_key(i64::from(lo), i64::from(hi), 0, idx);
    idx
}

mod indexing;
mod pass;

pub use indexing::{to_indexed, to_indexed_fast, to_non_indexed};
use pass::PassRequest;

pub fn subdivide(geometry: &TriSoup, request: SubdivideRequest<'_, '_>) -> SubdivideResult {
    let mut result = SubdivideResult::default();
    if geometry.pos.is_empty() || request.max_edge_length <= 0.0 {
        result.geometry = geometry.clone();
        return result;
    }
    let indexed = if request.fast {
        to_indexed_fast(geometry)
    } else {
        to_indexed(geometry)
    };
    let IndexedMesh {
        mut verts,
        indices,
        pos_canon_map,
        has_canon,
    } = indexed;
    let mut canon_map = if has_canon { Some(pos_canon_map) } else { None };
    let initial_tris = indices.len() / 3;
    let mut current_indices = indices;
    let mut current_excluded = request.face_excluded.to_vec();
    let mut current_parent: Vec<i32> = (0..initial_tris).map(|i| i as i32).collect();
    let mut on_progress = request.on_progress;
    let within = request.within;

    for iter in 0..SUBDIVIDE_MAX_ITERATIONS {
        if current_indices.len() / 3 >= request.safety_cap as usize {
            result.safety_cap_hit = true;
            break;
        }
        let mut pass = PassRequest {
            verts: &mut verts,
            indices: &current_indices,
            max_edge_length: request.max_edge_length,
            safety_cap: request.safety_cap,
            face_excluded: &current_excluded,
            pos_canon_map: canon_map.as_mut(),
            face_parent_id: &current_parent,
            within,
        };
        let pass_result = pass.run();
        current_indices = pass_result.indices;
        if !pass_result.face_excluded.is_empty() {
            current_excluded = pass_result.face_excluded;
        }
        if !pass_result.face_parent_id.is_empty() {
            current_parent = pass_result.face_parent_id;
        }
        if pass_result.capped || current_indices.len() / 3 >= request.safety_cap as usize {
            result.safety_cap_hit = true;
        }
        if let Some(callback) = on_progress.as_mut() {
            let max_edge_sq = current_indices
                .as_chunks::<3>()
                .0
                .iter()
                .fold(0.0f64, |acc, tri| {
                    acc.max(edge_len_sq(&verts, tri[0], tri[1]))
                        .max(edge_len_sq(&verts, tri[1], tri[2]))
                        .max(edge_len_sq(&verts, tri[2], tri[0]))
                });
            let fraction = (0.95f64).min(f64::from(iter + 1) / f64::from(SUBDIVIDE_MAX_ITERATIONS));
            if !callback(fraction, current_indices.len() / 3, max_edge_sq.sqrt()) {
                break;
            }
        }
        if !pass_result.changed || result.safety_cap_hit {
            break;
        }
    }
    result.geometry = to_non_indexed(&verts, &current_indices, &current_excluded);
    result.face_parent_id = current_parent;
    result
}
