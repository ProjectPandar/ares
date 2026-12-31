//! `TextureBakeRegularize.cpp`: sliver removal by short-edge collapse
//! (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::math::{
    Vec3d, add_assign_d, cast_d, cast_f, cross_d, dot_d, norm_d, scale_d, squared_norm_d, sub_d,
};

#[derive(Clone, Debug)]
pub struct RegularizeOptions {
    pub aspect_threshold: f64,
    pub slack: f64,
    pub aggressive_slack: f64,
    pub extreme_sliver_aspect: f64,
    pub max_normal_delta_cos: f64,
    pub aggressive_normal_delta_cos: f64,
    pub sharp_edge_cos: f64,
    pub maxrounds: i32,
    pub preserve_excluded: bool,
}

impl Default for RegularizeOptions {
    fn default() -> Self {
        Self {
            aspect_threshold: 5.0,
            slack: 3.0,
            aggressive_slack: 8.0,
            extreme_sliver_aspect: 8.0,
            max_normal_delta_cos: 0.965925826289,
            aggressive_normal_delta_cos: 0.906307787037,
            sharp_edge_cos: 0.866025403784,
            maxrounds: 8,
            preserve_excluded: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RegularizeRejectStats {
    pub frozen: usize,
    pub wing_count: usize,
    pub link_condition: usize,
    pub edge_cap: usize,
    pub normal_change: usize,
    pub degenerate: usize,
    pub folded_apex: usize,
}

#[derive(Clone, Debug, Default)]
pub struct RegularizeResult {
    pub geometry: TriSoup,
    pub face_parent_id: Vec<i32>,
    pub collapse_count: usize,
    pub reject_stats: RegularizeRejectStats,
}

#[derive(Default)]
struct SlotLists {
    head: Vec<i32>,
    next: Vec<i32>,
    prev: Vec<i32>,
}

impl SlotLists {
    fn init(&mut self, vertex_count: usize, slot_count: usize) {
        self.head.clear();
        self.head.resize(vertex_count, -1);
        self.next.clear();
        self.next.resize(slot_count, -1);
        self.prev.clear();
        self.prev.resize(slot_count, -1);
    }

    fn link(&mut self, s: i32, corners: &[i32]) {
        let v = corners[s as usize] as usize;
        let h = self.head[v];
        self.prev[s as usize] = -1;
        self.next[s as usize] = h;
        if h != -1 {
            self.prev[h as usize] = s;
        }
        self.head[v] = s;
    }

    fn unlink(&mut self, s: i32, corners: &[i32]) {
        let p = self.prev[s as usize];
        let n = self.next[s as usize];
        if p != -1 {
            self.next[p as usize] = n;
        } else {
            self.head[corners[s as usize] as usize] = n;
        }
        if n != -1 {
            self.prev[n as usize] = p;
        }
    }
}

struct Collapse {
    u: i32,
    v: i32,
    w0: usize,
    w1: usize,
    m: Vec3d,
}

struct CollapseProbe {
    u: i32,
    v: i32,
    m: Vec3d,
    eff_max_len_sq: f64,
    eff_normal_cos: f64,
}

fn freeze_excluded(state: &State, geometry: &TriSoup, frozen: &mut [u8]) {
    for (t, &w) in geometry.exclude_weight.iter().step_by(3).enumerate() {
        if w > 0.99f32 {
            for &vertex in &state.corners[t * 3..t * 3 + 3] {
                frozen[vertex as usize] = 1;
            }
        }
    }
}

struct SharpFreeze<'a> {
    state: &'a State<'a>,
    edge_seen: QuantizedPointMap,
    tri_thin2: Vec<f64>,
    frozen: Vec<u8>,
    extreme_aspect2: f64,
    sharp_edge_cos: f64,
}

impl SharpFreeze<'_> {
    fn mark_edge(&mut self, t: usize, u: i32, v: i32) {
        let lo = u.min(v);
        let hi = u.max(v);
        let (other, inserted) =
            self.edge_seen
                .get_or_insert_key(i64::from(lo), i64::from(hi), 0, t as i32);
        if inserted {
            return;
        }
        let other = other as usize;
        if self.tri_thin2[t] > self.extreme_aspect2 || self.tri_thin2[other] > self.extreme_aspect2
        {
            return;
        }
        if dot_d(self.state.tri_nrm[t], self.state.tri_nrm[other]) < self.sharp_edge_cos {
            self.frozen[u as usize] = 1;
            self.frozen[v as usize] = 1;
        }
    }
}

struct State<'a> {
    opts: &'a RegularizeOptions,
    vert: Vec<Vec3d>,
    corners: Vec<i32>,
    tri_nrm: Vec<Vec3d>,
    orig_nrm: Vec<Vec3d>,
    tri_deleted: Vec<u8>,
    slots: SlotLists,
    vert_stamp: Vec<u32>,
    tri_stamp: Vec<u32>,
    stamp_gen: u32,
    frozen_vert: Vec<u8>,
    stats: RegularizeRejectStats,
    wing_scratch: Vec<i32>,
    affected_scratch: Vec<i32>,
    extreme_aspect2: f64,
    base_max_len_sq: f64,
    aggr_max_len_sq: f64,
}

impl State<'_> {
    #[inline]
    fn sq_dist(&self, a: i32, b: i32) -> f64 {
        squared_norm_d(sub_d(self.vert[a as usize], self.vert[b as usize]))
    }

    fn recompute_face_normal(&mut self, t: usize) {
        let a = self.vert[self.corners[t * 3] as usize];
        let n = cross_d(
            sub_d(self.vert[self.corners[t * 3 + 1] as usize], a),
            sub_d(self.vert[self.corners[t * 3 + 2] as usize], a),
        );
        let len = norm_d(n);
        self.tri_nrm[t] = if len > 0.0 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0; 3]
        };
    }

    fn sharp_frozen_vertices(&self, extreme_aspect2: f64, sharp_edge_cos: f64) -> Vec<u8> {
        let tri_count = self.tri_deleted.len();
        let tri_thin2: Vec<f64> = (0..tri_count).map(|t| self.tri_aspect_sq(t)).collect();
        let mut freeze = SharpFreeze {
            state: self,
            edge_seen: QuantizedPointMap::new(1.0, (tri_count * 3).min(1 << 22)),
            tri_thin2,
            frozen: vec![0u8; self.vert.len()],
            extreme_aspect2,
            sharp_edge_cos,
        };
        for t in 0..tri_count {
            let corners = &self.corners[t * 3..t * 3 + 3];
            for (e, &u) in corners.iter().enumerate() {
                freeze.mark_edge(t, u, corners[(e + 1) % 3]);
            }
        }
        freeze.frozen
    }

    fn tri_aspect_sq(&self, t: usize) -> f64 {
        let a = self.vert[self.corners[t * 3] as usize];
        let ab = sub_d(self.vert[self.corners[t * 3 + 1] as usize], a);
        let ac = sub_d(self.vert[self.corners[t * 3 + 2] as usize], a);
        let bc = sub_d(
            self.vert[self.corners[t * 3 + 2] as usize],
            self.vert[self.corners[t * 3 + 1] as usize],
        );
        let lmax2 = squared_norm_d(ab)
            .max(squared_norm_d(ac))
            .max(squared_norm_d(bc));
        let cross2 = squared_norm_d(cross_d(ab, ac));
        if cross2 > 0.0 {
            lmax2 * lmax2 / cross2
        } else {
            f64::INFINITY
        }
    }

    fn third_vertex(&self, t: usize, u: i32, v: i32) -> i32 {
        let a = self.corners[t * 3];
        let b = self.corners[t * 3 + 1];
        let c = self.corners[t * 3 + 2];
        if a != u && a != v {
            a
        } else if b != u && b != v {
            b
        } else {
            c
        }
    }

    fn triangles_sharing_edge(&mut self, u: i32, v: i32) -> &[i32] {
        self.wing_scratch.clear();
        let mut s = self.slots.head[u as usize];
        while s != -1 {
            let t = (s as usize) / 3;
            if self.tri_deleted[t] == 0
                && (self.corners[t * 3] == v
                    || self.corners[t * 3 + 1] == v
                    || self.corners[t * 3 + 2] == v)
            {
                self.wing_scratch.push(t as i32);
            }
            s = self.slots.next[s as usize];
        }
        &self.wing_scratch
    }

    fn stamp_face_neighbors(&mut self, t: usize, v: i32, generation: u32) {
        for &x in &self.corners[t * 3..t * 3 + 3] {
            if x != v {
                self.vert_stamp[x as usize] = generation;
            }
        }
    }

    fn stamp_link_neighbors(&mut self, v: i32, generation: u32) {
        let mut s = self.slots.head[v as usize];
        while s != -1 {
            let t = (s as usize) / 3;
            if self.tri_deleted[t] == 0 {
                self.stamp_face_neighbors(t, v, generation);
            }
            s = self.slots.next[s as usize];
        }
    }

    fn face_link_violation(&self, t: usize, probe: (i32, i32, (i32, i32), u32)) -> bool {
        let (u, v, apexes, generation) = probe;
        self.corners[t * 3..t * 3 + 3].iter().any(|&x| {
            x != u
                && x != v
                && x != apexes.0
                && x != apexes.1
                && self.vert_stamp[x as usize] == generation
        })
    }

    fn link_violation(&mut self, u: i32, v: i32, apexes: (i32, i32), generation: u32) -> bool {
        let mut s = self.slots.head[u as usize];
        while s != -1 {
            let t = (s as usize) / 3;
            if self.tri_deleted[t] == 0 && self.face_link_violation(t, (u, v, apexes, generation)) {
                self.stats.link_condition += 1;
                return true;
            }
            s = self.slots.next[s as usize];
        }
        false
    }

    fn collect_endpoint_affected(&mut self, endpoint: i32, wings: (usize, usize), generation: u32) {
        let mut s = self.slots.head[endpoint as usize];
        while s != -1 {
            let t = (s as usize) / 3;
            if self.tri_deleted[t] == 0
                && t != wings.0
                && t != wings.1
                && self.tri_stamp[t] != generation
            {
                self.tri_stamp[t] = generation;
                self.affected_scratch.push(t as i32);
            }
            s = self.slots.next[s as usize];
        }
    }

    fn collect_affected(&mut self, u: i32, v: i32, w0: usize, w1: usize) {
        self.stamp_gen += 1;
        let generation = self.stamp_gen;
        self.affected_scratch.clear();
        for endpoint in [u, v] {
            self.collect_endpoint_affected(endpoint, (w0, w1), generation);
        }
    }

    fn corner_position(&self, t: usize, k: usize, probe: &CollapseProbe) -> Vec3d {
        let x = self.corners[t * 3 + k];
        if x == probe.u || x == probe.v {
            probe.m
        } else {
            self.vert[x as usize]
        }
    }

    fn validate_affected(&mut self, probe: &CollapseProbe) -> bool {
        for &ti in &self.affected_scratch {
            let t = ti as usize;
            let p: [Vec3d; 3] = std::array::from_fn(|k| self.corner_position(t, k, probe));
            let ab2 = squared_norm_d(sub_d(p[1], p[0]));
            let bc2 = squared_norm_d(sub_d(p[2], p[1]));
            let ca2 = squared_norm_d(sub_d(p[0], p[2]));
            if ab2 > probe.eff_max_len_sq
                || bc2 > probe.eff_max_len_sq
                || ca2 > probe.eff_max_len_sq
            {
                self.stats.edge_cap += 1;
                return false;
            }
            let n = cross_d(sub_d(p[1], p[0]), sub_d(p[2], p[0]));
            let nlen = norm_d(n);
            if nlen <= 0.0 {
                self.stats.degenerate += 1;
                return false;
            }
            let unit = [n[0] / nlen, n[1] / nlen, n[2] / nlen];
            if dot_d(unit, self.orig_nrm[t]) < probe.eff_normal_cos {
                self.stats.normal_change += 1;
                return false;
            }
        }
        true
    }
    fn apply_collapse(&mut self, collapse: &Collapse) {
        self.vert[collapse.u as usize] = collapse.m;
        for w in [collapse.w0, collapse.w1] {
            self.tri_deleted[w] = 1;
            for k in 0..3 {
                self.slots.unlink((w * 3 + k) as i32, &self.corners);
            }
        }
        let mut s = self.slots.head[collapse.v as usize];
        while s != -1 {
            let ns = self.slots.next[s as usize];
            self.slots.unlink(s, &self.corners);
            self.corners[s as usize] = collapse.u;
            self.slots.link(s, &self.corners);
            self.recompute_face_normal((s as usize) / 3);
            s = ns;
        }
        let mut s = self.slots.head[collapse.u as usize];
        while s != -1 {
            let t = (s as usize) / 3;
            if self.tri_deleted[t] == 0 {
                self.recompute_face_normal(t);
            }
            s = self.slots.next[s as usize];
        }
    }

    fn try_collapse(&mut self, u: i32, v: i32) -> bool {
        if u == v {
            return false;
        }
        if self.frozen_vert[u as usize] != 0 || self.frozen_vert[v as usize] != 0 {
            self.stats.frozen += 1;
            return false;
        }
        let wings = self.triangles_sharing_edge(u, v);
        if wings.len() != 2 {
            self.stats.wing_count += 1;
            return false;
        }
        let w0 = wings[0] as usize;
        let w1 = wings[1] as usize;
        let apex1 = self.third_vertex(w0, u, v);
        let apex2 = self.third_vertex(w1, u, v);
        if apex1 == apex2 {
            self.stats.folded_apex += 1;
            return false;
        }

        let w1a = self.tri_aspect_sq(w0);
        let w2a = self.tri_aspect_sq(w1);
        let either_extreme = w1a > self.extreme_aspect2 || w2a > self.extreme_aspect2;
        let both_extreme = w1a > self.extreme_aspect2 && w2a > self.extreme_aspect2;
        let eff_max_len_sq = if either_extreme {
            self.aggr_max_len_sq
        } else {
            self.base_max_len_sq
        };
        let eff_normal_cos = if both_extreme {
            self.opts.aggressive_normal_delta_cos
        } else {
            self.opts.max_normal_delta_cos
        };

        self.stamp_gen += 1;
        let generation = self.stamp_gen;
        self.stamp_link_neighbors(v, generation);
        if self.link_violation(u, v, (apex1, apex2), generation) {
            return false;
        }
        let m = scale_d(
            add_assign_tmp(self.vert[u as usize], self.vert[v as usize]),
            0.5,
        );
        self.collect_affected(u, v, w0, w1);
        let probe = CollapseProbe {
            u,
            v,
            m,
            eff_max_len_sq,
            eff_normal_cos,
        };
        if !self.validate_affected(&probe) {
            return false;
        }
        self.apply_collapse(&Collapse { u, v, w0, w1, m });
        true
    }
}

#[inline]
fn add_assign_tmp(a: Vec3d, b: Vec3d) -> Vec3d {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn regularize_mesh(
    geometry: &TriSoup,
    face_parent_id: &[i32],
    max_edge_length: f64,
    opts: &RegularizeOptions,
) -> RegularizeResult {
    let mut result = RegularizeResult::default();
    let tri_count = geometry.pos.len() / 3;
    if tri_count == 0 || max_edge_length <= 0.0 {
        result.geometry = geometry.clone();
        result.face_parent_id = face_parent_id.to_vec();
        return result;
    }
    let base_max_len_sq = (max_edge_length * opts.slack) * (max_edge_length * opts.slack);
    let aggr_max_len_sq =
        (max_edge_length * opts.aggressive_slack) * (max_edge_length * opts.aggressive_slack);
    let extreme_aspect2 = opts.extreme_sliver_aspect * opts.extreme_sliver_aspect;
    let aspect_thr2 = opts.aspect_threshold * opts.aspect_threshold;

    let mut pos_map = QuantizedPointMap::new(WELD_GRID_GEOMETRY, (tri_count * 3).min(1 << 22));
    let mut vert: Vec<Vec3d> = Vec::with_capacity(tri_count);
    let mut corners = vec![0i32; tri_count * 3];
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id, inserted) = pos_map.get_or_insert(p, vert.len() as i32);
        if inserted {
            vert.push(cast_d(p));
        }
        corners[i] = id;
    }
    let vert_count = vert.len();
    let tri_nrm = vec![[0.0; 3]; tri_count];
    let tri_deleted = vec![0u8; tri_count];
    result.face_parent_id = if face_parent_id.len() != tri_count {
        vec![0i32; tri_count]
    } else {
        face_parent_id.to_vec()
    };

    let mut state = State {
        opts,
        vert,
        corners,
        tri_nrm,
        orig_nrm: Vec::new(),
        tri_deleted,
        slots: SlotLists::default(),
        vert_stamp: vec![0u32; vert_count],
        tri_stamp: vec![0u32; tri_count],
        stamp_gen: 0,
        frozen_vert: vec![0u8; vert_count],
        stats: RegularizeRejectStats::default(),
        wing_scratch: Vec::new(),
        affected_scratch: Vec::new(),
        extreme_aspect2,
        base_max_len_sq,
        aggr_max_len_sq,
    };
    for t in 0..tri_count {
        state.recompute_face_normal(t);
    }
    state.orig_nrm = state.tri_nrm.clone();
    state.slots.init(vert_count, tri_count * 3);
    for s in 0..tri_count * 3 {
        state.slots.link(s as i32, &state.corners);
    }

    let mut frozen_vert = state.sharp_frozen_vertices(extreme_aspect2, opts.sharp_edge_cos);
    if opts.preserve_excluded && !geometry.exclude_weight.is_empty() {
        freeze_excluded(&state, geometry, &mut frozen_vert);
    }
    state.frozen_vert = frozen_vert;

    for _round in 0..opts.maxrounds {
        let mut round_aspect = vec![-1.0f64; tri_count];
        for (t, value) in round_aspect.iter_mut().enumerate() {
            if state.tri_deleted[t] != 0 {
                continue;
            }
            let a = state.corners[t * 3];
            let b = state.corners[t * 3 + 1];
            let c = state.corners[t * 3 + 2];
            if state
                .sq_dist(a, b)
                .min(state.sq_dist(b, c))
                .min(state.sq_dist(c, a))
                <= 0.0
            {
                continue;
            }
            let aspect2 = state.tri_aspect_sq(t);
            if aspect2 >= aspect_thr2 {
                *value = aspect2;
            }
        }
        let mut cand: Vec<(f64, i32)> = Vec::new();
        for (t, &aspect) in round_aspect.iter().enumerate() {
            if aspect >= 0.0 {
                cand.push((aspect, t as i32));
            }
        }
        cand.sort_by(|x, y| {
            if x.0 != y.0 {
                y.0.partial_cmp(&x.0).unwrap()
            } else {
                x.1.cmp(&y.1)
            }
        });
        let mut round_collapses = 0usize;
        for &(_, ti) in &cand {
            let t = ti as usize;
            if state.tri_deleted[t] != 0 {
                continue;
            }
            let a = state.corners[t * 3];
            let b = state.corners[t * 3 + 1];
            let c = state.corners[t * 3 + 2];
            let mut edges = [
                (state.sq_dist(a, b), a, b),
                (state.sq_dist(b, c), b, c),
                (state.sq_dist(c, a), c, a),
            ];
            edges.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            if state.try_collapse(edges[0].1, edges[0].2)
                || state.try_collapse(edges[1].1, edges[1].2)
                || state.try_collapse(edges[2].1, edges[2].2)
            {
                round_collapses += 1;
            }
        }
        result.collapse_count += round_collapses;
        if round_collapses == 0 {
            break;
        }
    }

    let have_weights = !geometry.exclude_weight.is_empty();
    let survivors = tri_count - state.tri_deleted.iter().filter(|&&d| d == 1).count();
    let mut out_parent = Vec::with_capacity(survivors);
    let mut out = TriSoup {
        pos: Vec::with_capacity(survivors * 3),
        nrm: Vec::new(),
        exclude_weight: if have_weights {
            Vec::with_capacity(survivors * 3)
        } else {
            Vec::new()
        },
    };
    for t in 0..tri_count {
        if state.tri_deleted[t] != 0 {
            continue;
        }
        for k in 0..3 {
            out.pos
                .push(cast_f(state.vert[state.corners[t * 3 + k] as usize]));
        }
        if have_weights {
            let w = geometry.exclude_weight[t * 3];
            out.exclude_weight.extend_from_slice(&[w, w, w]);
        }
        out_parent.push(result.face_parent_id[t]);
    }
    result.face_parent_id = out_parent;

    out.nrm = vec![[0.0; 3]; out.pos.len()];
    {
        let mut weld = QuantizedPointMap::new(WELD_GRID_GEOMETRY, out.pos.len());
        let mut vid = vec![0i32; out.pos.len()];
        let mut next = 0i32;
        for (i, &p) in out.pos.iter().enumerate() {
            let (id, inserted) = weld.get_or_insert(p, next);
            vid[i] = id;
            if inserted {
                next += 1;
            }
        }
        let mut vn = vec![[0.0; 3]; next as usize];
        for t in 0..out.pos.len() / 3 {
            let a = cast_d(out.pos[t * 3]);
            let n = cross_d(
                sub_d(cast_d(out.pos[t * 3 + 1]), a),
                sub_d(cast_d(out.pos[t * 3 + 2]), a),
            );
            for k in 0..3 {
                add_assign_d(&mut vn[vid[t * 3 + k] as usize], n);
            }
        }
        for i in 0..out.pos.len() {
            let n = vn[vid[i] as usize];
            let l = norm_d(n);
            out.nrm[i] = if l > 0.0 {
                cast_f([n[0] / l, n[1] / l, n[2] / l])
            } else {
                [0.0, 0.0, 1.0]
            };
        }
    }
    result.geometry = out;
    result.reject_stats = state.stats;
    result
}
