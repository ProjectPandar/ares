//! Collapse state and gates (`TextureBakeRegularize.cpp:57-400`).

use super::super::index::{QuantizedPointMap, TriSoup};
use super::super::math::{Vec3d, cross_d, dot_d, norm_d, scale_d, squared_norm_d, sub_d};
use super::slots::SlotLists;
use super::{RegularizeOptions, RegularizeRejectStats, add_assign_tmp};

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

pub(super) fn freeze_excluded(state: &State, geometry: &TriSoup, frozen: &mut [u8]) {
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
    pub(super) extreme_aspect2: f64,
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

pub(super) struct State<'a> {
    pub(super) opts: &'a RegularizeOptions,
    pub(super) vert: Vec<Vec3d>,
    pub(super) corners: Vec<i32>,
    pub(super) tri_nrm: Vec<Vec3d>,
    pub(super) orig_nrm: Vec<Vec3d>,
    pub(super) tri_deleted: Vec<u8>,
    pub(super) slots: SlotLists,
    pub(super) vert_stamp: Vec<u32>,
    pub(super) tri_stamp: Vec<u32>,
    pub(super) stamp_gen: u32,
    pub(super) frozen_vert: Vec<u8>,
    pub(super) stats: RegularizeRejectStats,
    pub(super) wing_scratch: Vec<i32>,
    pub(super) affected_scratch: Vec<i32>,
    pub(super) extreme_aspect2: f64,
    pub(super) base_max_len_sq: f64,
    pub(super) aggr_max_len_sq: f64,
}

impl State<'_> {
    #[inline]
    pub(super) fn sq_dist(&self, a: i32, b: i32) -> f64 {
        squared_norm_d(sub_d(self.vert[a as usize], self.vert[b as usize]))
    }

    pub(super) fn recompute_face_normal(&mut self, t: usize) {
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

    pub(super) fn sharp_frozen_vertices(
        &self,
        extreme_aspect2: f64,
        sharp_edge_cos: f64,
    ) -> Vec<u8> {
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

    pub(super) fn tri_aspect_sq(&self, t: usize) -> f64 {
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

    pub(super) fn try_collapse(&mut self, u: i32, v: i32) -> bool {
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
