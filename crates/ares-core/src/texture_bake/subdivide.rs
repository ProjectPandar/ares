//! `TextureBakeSubdivide.cpp`: graded global-marked-edge subdivision
//! (`3c88cf76` v2.5.5).

use std::collections::{HashMap, HashSet};

use super::index::{TriSoup, WELD_GRID_GEOMETRY};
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
    pos_canon_map: HashMap<(i64, i64, i64), i32>,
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

#[inline]
fn grid_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

#[inline]
fn point_key(p: Vec3f, quant: f64) -> (i64, i64, i64) {
    (
        grid_round(f64::from(p[0]) * quant),
        grid_round(f64::from(p[1]) * quant),
        grid_round(f64::from(p[2]) * quant),
    )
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
    cache: &mut HashMap<(i64, i64, i64), i32>,
    a: i32,
    b: i32,
    pos_canon_map: Option<&mut HashMap<(i64, i64, i64), i32>>,
) -> i32 {
    let lo = a.min(b);
    let hi = a.max(b);
    let key = (i64::from(lo), i64::from(hi), 0);
    if let Some(&cached) = cache.get(&key) {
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
        let key = point_key(mf, WELD_GRID_GEOMETRY);
        let canon = *map.entry(key).or_insert(idx);
        verts.canon.push(canon);
    }
    cache.insert(key, idx);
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

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors subdivide_pass in TextureBakeSubdivide.cpp"
)]
fn subdivide_pass(
    verts: &mut VertStore,
    indices: &[i32],
    max_edge_length: f64,
    safety_cap: i32,
    face_excluded: &[u8],
    mut pos_canon_map: Option<&mut HashMap<(i64, i64, i64), i32>>,
    face_parent_id: &[i32],
    within: Option<&SubdivideWithinFn<'_>>,
) -> PassResult {
    let max_sq = max_edge_length * max_edge_length;
    let tri_count = indices.len() / 3;
    let have_canon = !verts.canon.is_empty();

    let mut mid_cache: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut split_edges: HashSet<(i64, i64, i64)> = HashSet::new();

    let key_of = |v: i32| -> i64 {
        if have_canon {
            i64::from(verts.canon[v as usize])
        } else {
            i64::from(v)
        }
    };
    let key_pair = |a: i32, b: i32| -> (i64, i64, i64) {
        let u = key_of(a);
        let v = key_of(b);
        if u < v { (u, v, 0) } else { (v, u, 0) }
    };

    let too_long = |a: i32, b: i32| -> bool {
        let len_sq = edge_len_sq(verts, a, b);
        if len_sq <= max_sq {
            return false;
        }
        let Some(within) = within else {
            return true;
        };
        let len = len_sq.sqrt();
        within(
            &scale_d(add_d(verts.pos[a as usize], verts.pos[b as usize]), 0.5),
            0.5 * len + (len - max_edge_length) / SUBDIVIDE_GRADE,
        )
    };

    let mut want = vec![0u8; tri_count];
    for (t, w) in want.iter_mut().enumerate() {
        let a = indices[t * 3];
        let b = indices[t * 3 + 1];
        let c = indices[t * 3 + 2];
        *w = u8::from(too_long(a, b))
            | (u8::from(too_long(b, c)) << 1)
            | (u8::from(too_long(c, a)) << 2);
    }
    let mark_wanted = |t: usize, split_edges: &mut HashSet<(i64, i64, i64)>| {
        let a = indices[t * 3];
        let b = indices[t * 3 + 1];
        let c = indices[t * 3 + 2];
        if want[t] & 1 != 0 {
            let key = key_pair(a, b);
            split_edges.insert(key);
        }
        if want[t] & 2 != 0 {
            let key = key_pair(b, c);
            split_edges.insert(key);
        }
        if want[t] & 4 != 0 {
            let key = key_pair(c, a);
            split_edges.insert(key);
        }
    };
    let mut unreached = Vec::new();
    for t in 0..tri_count {
        if face_excluded.is_empty() || face_excluded[t] == 0 {
            mark_wanted(t, &mut split_edges);
        } else if within.is_some() && want[t] != 0 {
            unreached.push(t);
        }
    }
    loop {
        let before = unreached.len();
        let mut remaining = Vec::with_capacity(unreached.len());
        for t in unreached {
            let a = indices[t * 3];
            let b = indices[t * 3 + 1];
            let c = indices[t * 3 + 2];
            let reached = split_edges.contains(&key_pair(a, b))
                || split_edges.contains(&key_pair(b, c))
                || split_edges.contains(&key_pair(c, a));
            if reached {
                mark_wanted(t, &mut split_edges);
            } else {
                remaining.push(t);
            }
        }
        unreached = remaining;
        if unreached.len() == before {
            break;
        }
    }
    if split_edges.is_empty() {
        return PassResult {
            indices: indices.to_vec(),
            face_excluded: face_excluded.to_vec(),
            face_parent_id: face_parent_id.to_vec(),
            changed: false,
            capped: false,
        };
    }

    let mut tri_marks = vec![0u8; tri_count];
    let mut predicted = 0usize;
    for t in 0..tri_count {
        let a = indices[t * 3];
        let b = indices[t * 3 + 1];
        let c = indices[t * 3 + 2];
        let m = u8::from(split_edges.contains(&key_pair(a, b)))
            | (u8::from(split_edges.contains(&key_pair(b, c))) << 1)
            | (u8::from(split_edges.contains(&key_pair(c, a))) << 2);
        tri_marks[t] = m;
        let n = usize::from(m & 1) + usize::from((m >> 1) & 1) + usize::from((m >> 2) & 1);
        predicted += if n == 0 { 1 } else { n + 1 };
    }
    if predicted > safety_cap as usize {
        return PassResult {
            indices: indices.to_vec(),
            face_excluded: face_excluded.to_vec(),
            face_parent_id: face_parent_id.to_vec(),
            changed: false,
            capped: true,
        };
    }

    let mut out = PassResult {
        indices: vec![0; predicted * 3],
        face_excluded: if face_excluded.is_empty() {
            Vec::new()
        } else {
            vec![0; predicted]
        },
        face_parent_id: if face_parent_id.is_empty() {
            Vec::new()
        } else {
            vec![0; predicted]
        },
        changed: true,
        capped: false,
    };
    let mut wi = 0usize;
    let mut fi = 0usize;
    let mut emit_face_data = |excl: u8, pid: i32, times: usize| {
        for _ in 0..times {
            if !out.face_excluded.is_empty() {
                out.face_excluded[fi] = excl;
            }
            if !out.face_parent_id.is_empty() {
                out.face_parent_id[fi] = pid;
            }
            fi += 1;
        }
    };

    for t in 0..tri_count {
        let a = indices[t * 3];
        let b = indices[t * 3 + 1];
        let c = indices[t * 3 + 2];
        let excl = if face_excluded.is_empty() {
            0
        } else {
            face_excluded[t]
        };
        let pid = if face_parent_id.is_empty() {
            0
        } else {
            face_parent_id[t]
        };
        let s_ab = tri_marks[t] & 1 != 0;
        let s_bc = tri_marks[t] & 2 != 0;
        let s_ca = tri_marks[t] & 4 != 0;
        let n = usize::from(s_ab) + usize::from(s_bc) + usize::from(s_ca);
        if n == 0 {
            out.indices[wi] = a;
            out.indices[wi + 1] = b;
            out.indices[wi + 2] = c;
            wi += 3;
            emit_face_data(excl, pid, 1);
        } else if n == 3 {
            let m_ab = get_midpoint(verts, &mut mid_cache, a, b, pos_canon_map.as_deref_mut());
            let m_bc = get_midpoint(verts, &mut mid_cache, b, c, pos_canon_map.as_deref_mut());
            let m_ca = get_midpoint(verts, &mut mid_cache, c, a, pos_canon_map.as_deref_mut());
            let faces = [
                [a, m_ab, m_ca],
                [m_ab, b, m_bc],
                [m_ca, m_bc, c],
                [m_ab, m_bc, m_ca],
            ];
            for face in faces {
                out.indices[wi..wi + 3].copy_from_slice(&face);
                wi += 3;
            }
            emit_face_data(excl, pid, 4);
        } else if n == 1 {
            if s_ab {
                let m = get_midpoint(verts, &mut mid_cache, a, b, pos_canon_map.as_deref_mut());
                let faces = [[a, m, c], [m, b, c]];
                for face in faces {
                    out.indices[wi..wi + 3].copy_from_slice(&face);
                    wi += 3;
                }
            } else if s_bc {
                let m = get_midpoint(verts, &mut mid_cache, b, c, pos_canon_map.as_deref_mut());
                let faces = [[a, b, m], [a, m, c]];
                for face in faces {
                    out.indices[wi..wi + 3].copy_from_slice(&face);
                    wi += 3;
                }
            } else {
                let m = get_midpoint(verts, &mut mid_cache, c, a, pos_canon_map.as_deref_mut());
                let faces = [[a, b, m], [m, b, c]];
                for face in faces {
                    out.indices[wi..wi + 3].copy_from_slice(&face);
                    wi += 3;
                }
            }
            emit_face_data(excl, pid, 2);
        } else if !s_ab {
            let m_bc = get_midpoint(verts, &mut mid_cache, b, c, pos_canon_map.as_deref_mut());
            let m_ca = get_midpoint(verts, &mut mid_cache, c, a, pos_canon_map.as_deref_mut());
            let faces = [[a, b, m_bc], [a, m_bc, m_ca], [c, m_ca, m_bc]];
            for face in faces {
                out.indices[wi..wi + 3].copy_from_slice(&face);
                wi += 3;
            }
            emit_face_data(excl, pid, 3);
        } else if !s_bc {
            let m_ab = get_midpoint(verts, &mut mid_cache, a, b, pos_canon_map.as_deref_mut());
            let m_ca = get_midpoint(verts, &mut mid_cache, c, a, pos_canon_map.as_deref_mut());
            let faces = [[a, m_ab, m_ca], [m_ab, b, c], [m_ab, c, m_ca]];
            for face in faces {
                out.indices[wi..wi + 3].copy_from_slice(&face);
                wi += 3;
            }
            emit_face_data(excl, pid, 3);
        } else {
            let m_ab = get_midpoint(verts, &mut mid_cache, a, b, pos_canon_map.as_deref_mut());
            let m_bc = get_midpoint(verts, &mut mid_cache, b, c, pos_canon_map.as_deref_mut());
            let faces = [[b, m_bc, m_ab], [a, m_ab, m_bc], [a, m_bc, c]];
            for face in faces {
                out.indices[wi..wi + 3].copy_from_slice(&face);
                wi += 3;
            }
            emit_face_data(excl, pid, 3);
        }
    }
    out
}

pub fn to_indexed_fast(geometry: &TriSoup) -> IndexedMesh {
    let mut out = IndexedMesh::default();
    let n = geometry.pos.len();
    let mut vert_map: HashMap<(i64, i64, i64), i32> = HashMap::new();
    out.indices.resize(n, 0);
    let has_w = !geometry.exclude_weight.is_empty();
    for i in 0..n {
        let p = geometry.pos[i];
        let nf = if geometry.nrm.is_empty() {
            [0.0, 0.0, 1.0]
        } else {
            geometry.nrm[i]
        };
        let key = point_key(p, WELD_GRID_GEOMETRY);
        let inserted = !vert_map.contains_key(&key);
        let idx = *vert_map.entry(key).or_insert(out.verts.count() as i32);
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
    for i in 0..n {
        let p = geometry.pos[i];
        let key = point_key(p, WELD_GRID_GEOMETRY);
        let fresh_position = !out.pos_canon_map.contains_key(&key);
        let canon_id = *out
            .pos_canon_map
            .entry(key)
            .or_insert(out.verts.count() as i32);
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
    normalize_store_normals(&mut out.verts);
    out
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
    for t in 0..tri_count {
        let have_face_flag = !face_excluded.is_empty();
        let face_w = if have_face_flag {
            if face_excluded[t] != 0 {
                1.0f32
            } else {
                0.0f32
            }
        } else {
            0.0f32
        };
        for v in 0..3 {
            let vidx = indices[t * 3 + v] as usize;
            out.pos[t * 3 + v] = cast_f(verts.pos[vidx]);
            out.nrm[t * 3 + v] = cast_f(verts.nrm[vidx]);
            if want_weights {
                out.exclude_weight[t * 3 + v] = if have_face_flag {
                    face_w
                } else {
                    verts.wgt[vidx] as f32
                };
            }
        }
    }
    out
}

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors subdivide in TextureBakeSubdivide.cpp"
)]
pub fn subdivide(
    geometry: &TriSoup,
    max_edge_length: f64,
    face_excluded: &[u8],
    fast: bool,
    safety_cap: i32,
    mut on_progress: Option<&mut SubdivideProgressFn<'_>>,
    within: Option<&SubdivideWithinFn<'_>>,
) -> SubdivideResult {
    let mut result = SubdivideResult::default();
    if geometry.pos.is_empty() || max_edge_length <= 0.0 {
        result.geometry = geometry.clone();
        return result;
    }
    let indexed = if fast {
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
    let mut current_excluded = face_excluded.to_vec();
    let mut current_parent: Vec<i32> = (0..initial_tris).map(|i| i as i32).collect();

    for iter in 0..SUBDIVIDE_MAX_ITERATIONS {
        if current_indices.len() / 3 >= safety_cap as usize {
            result.safety_cap_hit = true;
            break;
        }
        let pass = subdivide_pass(
            &mut verts,
            &current_indices,
            max_edge_length,
            safety_cap,
            &current_excluded,
            canon_map.as_mut(),
            &current_parent,
            within,
        );
        current_indices = pass.indices;
        if !pass.face_excluded.is_empty() {
            current_excluded = pass.face_excluded;
        }
        if !pass.face_parent_id.is_empty() {
            current_parent = pass.face_parent_id;
        }
        if pass.capped || current_indices.len() / 3 >= safety_cap as usize {
            result.safety_cap_hit = true;
        }
        if let Some(callback) = on_progress.as_mut() {
            let mut max_edge_sq = 0.0f64;
            for f in 0..current_indices.len() / 3 {
                let a = current_indices[f * 3];
                let b = current_indices[f * 3 + 1];
                let c = current_indices[f * 3 + 2];
                max_edge_sq = max_edge_sq
                    .max(edge_len_sq(&verts, a, b))
                    .max(edge_len_sq(&verts, b, c))
                    .max(edge_len_sq(&verts, c, a));
            }
            let fraction = (0.95f64).min(f64::from(iter + 1) / f64::from(SUBDIVIDE_MAX_ITERATIONS));
            if !callback(fraction, current_indices.len() / 3, max_edge_sq.sqrt()) {
                break;
            }
        }
        if !pass.changed || result.safety_cap_hit {
            break;
        }
    }
    result.geometry = to_non_indexed(&verts, &current_indices, &current_excluded);
    result.face_parent_id = current_parent;
    result
}
