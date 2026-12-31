//! `TextureBakeSubdivide.cpp`: graded global-marked-edge subdivision
//! (`3c88cf76` v2.5.5).

use std::collections::HashMap;

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::math::{
    Vec3d, Vec3f, add_assign_d, add_d, cast_d, cast_f, cross_d, dot_d, norm_d, scale_d,
    squared_norm_d, sub_d,
};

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
fn edge_len_sq(v: &VertStore, a: i32, b: i32) -> f64 {
    squared_norm_d(sub_d(v.pos[a as usize], v.pos[b as usize]))
}

fn normalize_store_normals(verts: &mut VertStore) {
    for n in &mut verts.nrm {
        let len = norm_d(*n);
        if len > 0.0 {
            *n = [n[0] / len, n[1] / len, n[2] / len];
        } else {
            *n = [0.0, 0.0, 1.0];
        }
    }
}

fn get_midpoint(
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

#[derive(Default)]
struct PassResult {
    indices: Vec<i32>,
    face_excluded: Vec<u8>,
    face_parent_id: Vec<i32>,
    changed: bool,
    capped: bool,
}

struct PassRequest<'a, 'b> {
    verts: &'a mut VertStore,
    indices: &'a [i32],
    max_edge_length: f64,
    safety_cap: i32,
    face_excluded: &'a [u8],
    pos_canon_map: Option<&'a mut QuantizedPointMap>,
    face_parent_id: &'a [i32],
    within: Option<&'a SubdivideWithinFn<'b>>,
}

impl PassRequest<'_, '_> {
    fn key_of(&self, v: i32) -> i64 {
        if self.verts.canon.is_empty() {
            i64::from(v)
        } else {
            i64::from(self.verts.canon[v as usize])
        }
    }

    fn key_pair(&self, a: i32, b: i32) -> (i64, i64) {
        let u = self.key_of(a);
        let v = self.key_of(b);
        if u < v { (u, v) } else { (v, u) }
    }

    fn too_long(&self, a: i32, b: i32) -> bool {
        let max_sq = self.max_edge_length * self.max_edge_length;
        let len_sq = edge_len_sq(self.verts, a, b);
        if len_sq <= max_sq {
            return false;
        }
        let Some(within) = self.within else {
            return true;
        };
        let len = len_sq.sqrt();
        within(
            &scale_d(
                add_d(self.verts.pos[a as usize], self.verts.pos[b as usize]),
                0.5,
            ),
            0.5 * len + (len - self.max_edge_length) / SUBDIVIDE_GRADE,
        )
    }

    fn mark_wanted(&self, t: usize, want: &[u8], split_edges: &mut QuantizedPointMap) {
        let a = self.indices[t * 3];
        let b = self.indices[t * 3 + 1];
        let c = self.indices[t * 3 + 2];
        if want[t] & 1 != 0 {
            let (u, v) = self.key_pair(a, b);
            split_edges.get_or_insert_key(u, v, 0, 1);
        }
        if want[t] & 2 != 0 {
            let (u, v) = self.key_pair(b, c);
            split_edges.get_or_insert_key(u, v, 0, 1);
        }
        if want[t] & 4 != 0 {
            let (u, v) = self.key_pair(c, a);
            split_edges.get_or_insert_key(u, v, 0, 1);
        }
    }

    fn marked(&self, split_edges: &QuantizedPointMap, a: i32, b: i32) -> bool {
        let (u, v) = self.key_pair(a, b);
        split_edges.get_key(u, v, 0) != -1
    }

    fn split_unreached(
        &self,
        unreached: Vec<usize>,
        want: &[u8],
        split_edges: &mut QuantizedPointMap,
    ) -> Vec<usize> {
        let mut remaining = Vec::with_capacity(unreached.len());
        for t in unreached {
            let a = self.indices[t * 3];
            let b = self.indices[t * 3 + 1];
            let c = self.indices[t * 3 + 2];
            let reached = self.marked(split_edges, a, b)
                || self.marked(split_edges, b, c)
                || self.marked(split_edges, c, a);
            if reached {
                self.mark_wanted(t, want, split_edges);
            } else {
                remaining.push(t);
            }
        }
        remaining
    }

    fn unchanged(&self, capped: bool) -> PassResult {
        PassResult {
            indices: self.indices.to_vec(),
            face_excluded: self.face_excluded.to_vec(),
            face_parent_id: self.face_parent_id.to_vec(),
            changed: false,
            capped,
        }
    }

    fn run(&mut self) -> PassResult {
        let tri_count = self.indices.len() / 3;
        let expect = (1usize << 16).max(tri_count);
        let mut mid_cache = QuantizedPointMap::new(1.0, expect);
        let mut split_edges = QuantizedPointMap::new(1.0, expect);

        let mut want = vec![0u8; tri_count];
        for (t, slot) in want.iter_mut().enumerate() {
            let a = self.indices[t * 3];
            let b = self.indices[t * 3 + 1];
            let c = self.indices[t * 3 + 2];
            *slot = u8::from(self.too_long(a, b))
                | (u8::from(self.too_long(b, c)) << 1)
                | (u8::from(self.too_long(c, a)) << 2);
        }
        let mut unreached = Vec::new();
        for t in 0..tri_count {
            if self.face_excluded.is_empty() || self.face_excluded[t] == 0 {
                self.mark_wanted(t, &want, &mut split_edges);
            } else if self.within.is_some() && want[t] != 0 {
                unreached.push(t);
            }
        }
        loop {
            let before = unreached.len();
            unreached = self.split_unreached(unreached, &want, &mut split_edges);
            if unreached.len() == before {
                break;
            }
        }
        if split_edges.size() == 0 {
            return self.unchanged(false);
        }

        let mut tri_marks = vec![0u8; tri_count];
        let mut predicted = 0usize;
        for (slot, tri) in tri_marks.iter_mut().zip(self.indices.as_chunks::<3>().0) {
            let m = u8::from(self.marked(&split_edges, tri[0], tri[1]))
                | (u8::from(self.marked(&split_edges, tri[1], tri[2])) << 1)
                | (u8::from(self.marked(&split_edges, tri[2], tri[0])) << 2);
            *slot = m;
            let n = usize::from(m & 1) + usize::from((m >> 1) & 1) + usize::from((m >> 2) & 1);
            predicted += if n == 0 { 1 } else { n + 1 };
        }
        if predicted > self.safety_cap as usize {
            return self.unchanged(true);
        }

        let mut out = PassResult {
            indices: vec![0; predicted * 3],
            face_excluded: if self.face_excluded.is_empty() {
                Vec::new()
            } else {
                vec![0; predicted]
            },
            face_parent_id: if self.face_parent_id.is_empty() {
                Vec::new()
            } else {
                vec![0; predicted]
            },
            changed: true,
            capped: false,
        };
        let mut emitter = Emitter {
            verts: self.verts,
            mid_cache: &mut mid_cache,
            pos_canon_map: self.pos_canon_map.take(),
            out: &mut out,
            wi: 0,
            fi: 0,
        };
        for (t, (&tri, &marks)) in self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&tri_marks)
            .enumerate()
        {
            let excl = if self.face_excluded.is_empty() {
                0
            } else {
                self.face_excluded[t]
            };
            let pid = if self.face_parent_id.is_empty() {
                0
            } else {
                self.face_parent_id[t]
            };
            emitter.triangle(tri, marks, (excl, pid));
        }
        out
    }
}

struct Emitter<'a> {
    verts: &'a mut VertStore,
    mid_cache: &'a mut QuantizedPointMap,
    pos_canon_map: Option<&'a mut QuantizedPointMap>,
    out: &'a mut PassResult,
    wi: usize,
    fi: usize,
}

impl Emitter<'_> {
    fn midpoint(&mut self, a: i32, b: i32) -> i32 {
        get_midpoint(
            self.verts,
            self.mid_cache,
            a,
            b,
            self.pos_canon_map.as_deref_mut(),
        )
    }

    fn emit(&mut self, faces: &[[i32; 3]]) {
        for face in faces {
            self.out.indices[self.wi..self.wi + 3].copy_from_slice(face);
            self.wi += 3;
        }
    }

    fn emit_face_data(&mut self, excl: u8, pid: i32, times: usize) {
        for _ in 0..times {
            if !self.out.face_excluded.is_empty() {
                self.out.face_excluded[self.fi] = excl;
            }
            if !self.out.face_parent_id.is_empty() {
                self.out.face_parent_id[self.fi] = pid;
            }
            self.fi += 1;
        }
    }

    fn triangle(&mut self, tri: [i32; 3], marks: u8, meta: (u8, i32)) {
        let [a, b, c] = tri;
        let s_ab = marks & 1 != 0;
        let s_bc = marks & 2 != 0;
        let s_ca = marks & 4 != 0;
        let n = usize::from(s_ab) + usize::from(s_bc) + usize::from(s_ca);
        let (faces, count): (Vec<[i32; 3]>, usize) = if n == 0 {
            (vec![tri], 1)
        } else if n == 3 {
            let m_ab = self.midpoint(a, b);
            let m_bc = self.midpoint(b, c);
            let m_ca = self.midpoint(c, a);
            (
                vec![
                    [a, m_ab, m_ca],
                    [m_ab, b, m_bc],
                    [m_ca, m_bc, c],
                    [m_ab, m_bc, m_ca],
                ],
                4,
            )
        } else if n == 1 {
            let faces = if s_ab {
                let m = self.midpoint(a, b);
                [[a, m, c], [m, b, c]]
            } else if s_bc {
                let m = self.midpoint(b, c);
                [[a, b, m], [a, m, c]]
            } else {
                let m = self.midpoint(c, a);
                [[a, b, m], [m, b, c]]
            };
            (faces.to_vec(), 2)
        } else {
            self.two_marks(tri, (s_ab, s_bc))
        };
        self.emit(&faces);
        self.emit_face_data(meta.0, meta.1, count);
    }

    fn two_marks(&mut self, tri: [i32; 3], flags: (bool, bool)) -> (Vec<[i32; 3]>, usize) {
        let [a, b, c] = tri;
        let (s_ab, s_bc) = flags;
        let faces = if !s_ab {
            let m_bc = self.midpoint(b, c);
            let m_ca = self.midpoint(c, a);
            [[a, b, m_bc], [a, m_bc, m_ca], [c, m_ca, m_bc]]
        } else if !s_bc {
            let m_ab = self.midpoint(a, b);
            let m_ca = self.midpoint(c, a);
            [[a, m_ab, m_ca], [m_ab, b, c], [m_ab, c, m_ca]]
        } else {
            let m_ab = self.midpoint(a, b);
            let m_bc = self.midpoint(b, c);
            [[b, m_bc, m_ab], [a, m_ab, m_bc], [a, m_bc, c]]
        };
        (faces.to_vec(), 3)
    }
}

pub fn to_indexed_fast(geometry: &TriSoup) -> IndexedMesh {
    let mut out = IndexedMesh::default();
    let n = geometry.pos.len();
    let mut vert_map = QuantizedPointMap::new(WELD_GRID_GEOMETRY, n.min(1 << 22));
    out.indices.resize(n, 0);
    let has_w = !geometry.exclude_weight.is_empty();
    for (i, &p) in geometry.pos.iter().enumerate() {
        let nf = if geometry.nrm.is_empty() {
            [0.0, 0.0, 1.0]
        } else {
            geometry.nrm[i]
        };
        let (idx, inserted) = vert_map.get_or_insert(p, out.verts.count() as i32);
        if inserted {
            out.verts.push(cast_d(p), cast_d(nf));
            if has_w {
                out.verts.wgt.push(f64::from(geometry.exclude_weight[i]));
            }
        } else {
            add_assign_d(&mut out.verts.nrm[idx as usize], cast_d(nf));
            if has_w && f64::from(geometry.exclude_weight[i]) > out.verts.wgt[idx as usize] {
                out.verts.wgt[idx as usize] = f64::from(geometry.exclude_weight[i]);
            }
        }
        out.indices[i] = idx;
    }
    normalize_store_normals(&mut out.verts);
    out
}

pub fn to_indexed(geometry: &TriSoup) -> IndexedMesh {
    let mut out = IndexedMesh {
        has_canon: true,
        ..IndexedMesh::default()
    };
    let n = geometry.pos.len();
    let has_w = !geometry.exclude_weight.is_empty();
    let sharp_cos = (SUBDIVIDE_SHARP_ANGLE_DEG * std::f64::consts::PI / 180.0).cos();
    let mut face_unit = vec![[0.0; 3]; n];
    let mut face_raw = vec![[0.0; 3]; n];
    for f in 0..n / 3 {
        let t = f * 3;
        let a = cast_d(geometry.pos[t]);
        let r = cross_d(
            sub_d(cast_d(geometry.pos[t + 1]), a),
            sub_d(cast_d(geometry.pos[t + 2]), a),
        );
        let len = norm_d(r);
        let u = if len > 0.0 {
            [r[0] / len, r[1] / len, r[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        for v in 0..3 {
            face_unit[t + v] = u;
            face_raw[t + v] = r;
        }
    }
    out.indices.resize(n, 0);
    struct Cluster {
        idx: i32,
        fn_unit: Vec3d,
    }
    let mut clusters_by_canon: HashMap<i32, Vec<Cluster>> = HashMap::new();
    let mut pos_canon_map = QuantizedPointMap::new(WELD_GRID_GEOMETRY, n.min(1 << 22));
    for i in 0..n {
        let p = geometry.pos[i];
        let (canon_id, fresh_position) = pos_canon_map.get_or_insert(p, out.verts.count() as i32);
        let add_vertex = |verts: &mut VertStore, canon: i32| -> i32 {
            let idx = verts.push(cast_d(p), face_raw[i]);
            if has_w {
                verts.wgt.push(f64::from(geometry.exclude_weight[i]));
            }
            verts.canon.push(canon);
            idx
        };
        if fresh_position {
            let idx = add_vertex(&mut out.verts, canon_id);
            clusters_by_canon
                .entry(canon_id)
                .or_default()
                .push(Cluster {
                    idx,
                    fn_unit: face_unit[i],
                });
            out.indices[i] = idx;
            continue;
        }
        let clusters = clusters_by_canon.get_mut(&canon_id).unwrap();
        let mut matched = false;
        for cl in clusters.iter_mut() {
            if dot_d(cl.fn_unit, face_unit[i]) < sharp_cos {
                continue;
            }
            add_assign_d(&mut out.verts.nrm[cl.idx as usize], face_raw[i]);
            if has_w && f64::from(geometry.exclude_weight[i]) > out.verts.wgt[cl.idx as usize] {
                out.verts.wgt[cl.idx as usize] = f64::from(geometry.exclude_weight[i]);
            }
            add_assign_d(&mut cl.fn_unit, face_unit[i]);
            let rl = norm_d(cl.fn_unit);
            if rl > 0.0 {
                cl.fn_unit = [cl.fn_unit[0] / rl, cl.fn_unit[1] / rl, cl.fn_unit[2] / rl];
            }
            out.indices[i] = cl.idx;
            matched = true;
            break;
        }
        if !matched {
            let idx = add_vertex(&mut out.verts, canon_id);
            clusters.push(Cluster {
                idx,
                fn_unit: face_unit[i],
            });
            out.indices[i] = idx;
        }
    }
    out.pos_canon_map = pos_canon_map;
    normalize_store_normals(&mut out.verts);
    out
}

fn corner_weight(have_face_flag: bool, face_w: f32, weights: &[f64], vidx: usize) -> f32 {
    if have_face_flag {
        face_w
    } else {
        weights[vidx] as f32
    }
}

pub fn to_non_indexed(verts: &VertStore, indices: &[i32], face_excluded: &[u8]) -> TriSoup {
    let tri_count = indices.len() / 3;
    let mut out = TriSoup {
        pos: vec![[0.0; 3]; tri_count * 3],
        nrm: vec![[0.0; 3]; tri_count * 3],
        exclude_weight: Vec::new(),
    };
    let want_weights = !face_excluded.is_empty() || !verts.wgt.is_empty();
    if want_weights {
        out.exclude_weight.resize(tri_count * 3, 0.0);
    }
    let have_face_flag = !face_excluded.is_empty();
    for (t, tri) in indices.as_chunks::<3>().0.iter().enumerate() {
        let face_w = if have_face_flag && face_excluded[t] != 0 {
            1.0f32
        } else {
            0.0f32
        };
        for (v, &index) in tri.iter().enumerate() {
            let vidx = index as usize;
            out.pos[t * 3 + v] = cast_f(verts.pos[vidx]);
            out.nrm[t * 3 + v] = cast_f(verts.nrm[vidx]);
            if want_weights {
                out.exclude_weight[t * 3 + v] =
                    corner_weight(have_face_flag, face_w, &verts.wgt, vidx);
            }
        }
    }
    out
}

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
