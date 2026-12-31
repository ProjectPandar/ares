//! Decimator state, quadrics, creases and heap seeding (`TextureBakeDecimate.cpp:50-300`).

use super::super::index::QuantizedPointMap;
use super::super::math::{Vec3d, cross_d, dot_d, norm_d, squared_norm_d, sub_d};
use super::heap::{HeapEntry, heap_push};
use super::quadric::{Quadric, eval_sum, face_normal_unit, solve_q};
use super::slots::{EdgeRec, VfSlots, record_edge};
use super::{DECIMATE_CREASE_COS, DECIMATE_CREASE_WEIGHT, DECIMATE_FLIP_DOT, DecimateProgressFn};

pub(super) struct Decimator<'a, 'b> {
    pub(super) pos: Vec<Vec3d>,
    pub(super) faces: Vec<i32>,
    pub(super) face_count: usize,
    pub(super) locked_vert: Vec<u8>,
    pub(super) quadrics: Vec<Quadric>,
    pub(super) slots: VfSlots,
    pub(super) active: Vec<u8>,
    pub(super) version: Vec<u32>,
    pub(super) nb_stamp: Vec<u32>,
    pub(super) lk_stamp: Vec<u32>,
    pub(super) epoch: u32,
    pub(super) lk_epoch: u32,
    pub(super) active_faces: usize,
    pub(super) heap: Vec<HeapEntry>,
    pub(super) pops: usize,
    pub(super) stale_pops: usize,
    pub(super) compactions: usize,
    pub(super) target_triangles: usize,
    pub(super) harvest_flat: bool,
    pub(super) harvest_ceil: f64,
    pub(super) reached_target: bool,
    pub(super) target_cost_detail: bool,
    pub(super) on_progress: Option<&'a mut DecimateProgressFn<'b>>,
    pub(super) face_color: &'a [i32],
    pub(super) locked_over_budget: bool,
}

impl Decimator<'_, '_> {
    pub(super) fn is_stale(&self, e: &HeapEntry) -> bool {
        self.active[e.v1 as usize] == 0
            || self.active[e.v2 as usize] == 0
            || self.version[e.v1 as usize] != e.ver1
            || self.version[e.v2 as usize] != e.ver2
    }

    pub(super) fn collapse_target(&self, v1: i32, v2: i32) -> Vec3d {
        let mut p = [0.0; 3];
        if !solve_q(&self.quadrics, v1, v2, &mut p) {
            let mid = [
                (self.pos[v1 as usize][0] + self.pos[v2 as usize][0]) * 0.5,
                (self.pos[v1 as usize][1] + self.pos[v2 as usize][1]) * 0.5,
                (self.pos[v1 as usize][2] + self.pos[v2 as usize][2]) * 0.5,
            ];
            let e1 = eval_sum(&self.quadrics, v1, v2, self.pos[v1 as usize]);
            let e2 = eval_sum(&self.quadrics, v1, v2, self.pos[v2 as usize]);
            let em = eval_sum(&self.quadrics, v1, v2, mid);
            let emin = e1.min(e2).min(em);
            let etol = emin * 1e-2 + 1e-12;
            if em <= emin + etol {
                p = mid;
            } else if e1 <= e2 {
                p = self.pos[v1 as usize];
            } else {
                p = self.pos[v2 as usize];
            }
        }
        p
    }

    pub(super) fn push_edge(&mut self, v1: i32, v2: i32) {
        let p = self.collapse_target(v1, v2);
        let len2 = squared_norm_d(sub_d(self.pos[v2 as usize], self.pos[v1 as usize]));
        heap_push(
            &mut self.heap,
            HeapEntry {
                cost: eval_sum(&self.quadrics, v1, v2, p) + len2 * 1e-8,
                v1,
                v2,
                ver1: self.version[v1 as usize],
                ver2: self.version[v2 as usize],
            },
        );
    }

    pub(super) fn quadrics(&mut self) {
        let mut planes = vec![[0.0f64; 4]; self.face_count];
        for (f, face) in self.faces.as_chunks::<3>().0.iter().enumerate() {
            if face[0] < 0 {
                continue;
            }
            let nrm = face_normal_unit(&self.pos, face[0], face[1], face[2]);
            if nrm[0] != 0.0 || nrm[1] != 0.0 || nrm[2] != 0.0 {
                planes[f] = [
                    nrm[0],
                    nrm[1],
                    nrm[2],
                    -dot_d(nrm, self.pos[face[0] as usize]),
                ];
            }
        }
        for (f, face) in self.faces.as_chunks::<3>().0.iter().enumerate() {
            let pl = planes[f];
            if pl[0] == 0.0 && pl[1] == 0.0 && pl[2] == 0.0 {
                continue;
            }
            for &v in face {
                self.quadrics[v as usize].add_plane(pl[0], pl[1], pl[2], pl[3]);
            }
        }
    }

    pub(super) fn creases(&mut self) {
        let mut edges: Vec<EdgeRec> = Vec::new();
        let mut edge_idx = QuantizedPointMap::new(1.0, (self.face_count * 3).min(1 << 22));
        for (f, face) in self.faces.as_chunks::<3>().0.iter().enumerate() {
            if face[0] >= 0 {
                self.collect_crease_edges(*face, f, &mut edges, &mut edge_idx);
            }
        }
        let sqrt_w = DECIMATE_CREASE_WEIGHT.sqrt();
        for er in &edges {
            if er.count == 2 {
                self.add_crease(er, sqrt_w);
            }
        }
    }

    pub(super) fn collect_crease_edges(
        &self,
        face: [i32; 3],
        f: usize,
        edges: &mut Vec<EdgeRec>,
        edge_idx: &mut QuantizedPointMap,
    ) {
        for (e, &va) in face.iter().enumerate() {
            let vb = face[(e + 1) % 3];
            let lo = va.min(vb);
            let hi = va.max(vb);
            let (ei, inserted) =
                edge_idx.get_or_insert_key(i64::from(lo), i64::from(hi), 0, edges.len() as i32);
            record_edge(edges, ei, inserted, f, [lo, hi]);
        }
    }

    pub(super) fn add_crease(&mut self, er: &EdgeRec, sqrt_w: f64) {
        let f0 = er.f0 as usize;
        let f1 = er.f1 as usize;
        let va = er.va;
        let vb = er.vb;
        let n0 = face_normal_unit(
            &self.pos,
            self.faces[f0 * 3],
            self.faces[f0 * 3 + 1],
            self.faces[f0 * 3 + 2],
        );
        let n1 = face_normal_unit(
            &self.pos,
            self.faces[f1 * 3],
            self.faces[f1 * 3 + 1],
            self.faces[f1 * 3 + 2],
        );
        let color_edge =
            self.face_color.len() > f0.max(f1) && self.face_color[f0] != self.face_color[f1];
        if !color_edge && dot_d(n0, n1) >= DECIMATE_CREASE_COS {
            return;
        }
        let e = sub_d(self.pos[vb as usize], self.pos[va as usize]);
        let elen = norm_d(e);
        if elen <= 0.0 {
            return;
        }
        let ed = [e[0] / elen, e[1] / elen, e[2] / elen];
        for fn_v in [n0, n1] {
            let pn = cross_d(fn_v, ed);
            let plen = norm_d(pn);
            if plen < 1e-10 {
                continue;
            }
            let pn = [pn[0] / plen, pn[1] / plen, pn[2] / plen];
            let d = -dot_d(pn, self.pos[va as usize]);
            for v in [va, vb] {
                self.quadrics[v as usize].add_plane(
                    pn[0] * sqrt_w,
                    pn[1] * sqrt_w,
                    pn[2] * sqrt_w,
                    d * sqrt_w,
                );
            }
        }
    }

    pub(super) fn init_slots(&mut self) {
        let slots = self.face_count * 3;
        let mut out = VfSlots {
            head: vec![-1; self.pos.len()],
            count: vec![0; self.pos.len()],
            slot_face: vec![0; slots],
            slot_vert: vec![0; slots],
            slot_next: vec![-1; slots],
            slot_prev: vec![-1; slots],
            face_slot: vec![-1; slots],
        };
        for (f, face) in self.faces.as_chunks::<3>().0.iter().enumerate() {
            for (k, &v) in face.iter().enumerate() {
                out.link_slot((f * 3 + k) as i32, f, v);
            }
        }
        self.slots = out;
    }

    pub(super) fn seed_heap(&mut self) {
        let mut seed_seen = QuantizedPointMap::new(1.0, (self.face_count * 3).min(1 << 22));
        for f in 0..self.face_count {
            let face = [
                self.faces[f * 3],
                self.faces[f * 3 + 1],
                self.faces[f * 3 + 2],
            ];
            if face[0] >= 0 {
                self.seed_face(face, &mut seed_seen);
            }
        }
    }

    pub(super) fn seed_face(&mut self, face: [i32; 3], seed_seen: &mut QuantizedPointMap) {
        for (e, &va) in face.iter().enumerate() {
            let vb = face[(e + 1) % 3];
            self.seed_edge(va, vb, seed_seen);
        }
    }

    pub(super) fn seed_edge(&mut self, va: i32, vb: i32, seed_seen: &mut QuantizedPointMap) {
        if !self.locked_vert.is_empty()
            && (self.locked_vert[va as usize] != 0 || self.locked_vert[vb as usize] != 0)
        {
            return;
        }
        let (_, inserted) =
            seed_seen.get_or_insert_key(i64::from(va.min(vb)), i64::from(va.max(vb)), 0, 1);
        if inserted {
            self.push_edge(va, vb);
        }
    }

    pub(super) fn shared_face_count(&self, v1: i32, v2: i32) -> i32 {
        let mut count = 0;
        let mut s = self.slots.head[v1 as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            if self.faces[f * 3] >= 0 && self.faces[f * 3..f * 3 + 3].contains(&v2) {
                count += 1;
            }
            if count >= 2 {
                return 2;
            }
            s = self.slots.slot_next[s as usize];
        }
        count
    }

    pub(super) fn has_link_violation(&mut self, v1: i32, v2: i32, ep: u32) -> bool {
        self.stamp_link_faces(v1, ep);
        if self.mark_shared_apexes(v1, v2, ep) > 2 {
            return true;
        }
        self.link_vertex_violation(v1, v2, ep)
    }

    pub(super) fn stamp_link_faces(&mut self, v1: i32, ep: u32) {
        let mut s = self.slots.head[v1 as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            if self.faces[f * 3] >= 0 {
                self.stamp_face_link(f, v1, ep);
            }
            s = self.slots.slot_next[s as usize];
        }
    }

    pub(super) fn stamp_face_link(&mut self, f: usize, v1: i32, ep: u32) {
        for &x in &self.faces[f * 3..f * 3 + 3] {
            if x != v1 {
                self.lk_stamp[x as usize] = ep;
            }
        }
    }

    pub(super) fn mark_shared_apexes(&mut self, v1: i32, v2: i32, ep: u32) -> usize {
        let mut shared = 0;
        let mut s = self.slots.head[v1 as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            if self.faces[f * 3] >= 0 {
                shared += self.mark_shared_face(f, v1, v2, ep);
            }
            s = self.slots.slot_next[s as usize];
        }
        shared
    }

    pub(super) fn mark_shared_face(&mut self, f: usize, v1: i32, v2: i32, ep: u32) -> usize {
        let a = self.faces[f * 3];
        let b = self.faces[f * 3 + 1];
        let c = self.faces[f * 3 + 2];
        if a != v2 && b != v2 && c != v2 {
            return 0;
        }
        let apex = if a != v1 && a != v2 {
            a
        } else if b != v1 && b != v2 {
            b
        } else {
            c
        };
        self.lk_stamp[apex as usize] = ep + 1;
        1
    }

    pub(super) fn link_vertex_violation(&self, v1: i32, v2: i32, ep: u32) -> bool {
        let mut s = self.slots.head[v2 as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            if self.faces[f * 3] >= 0 && self.face_link_violation(f, v1, v2, ep) {
                return true;
            }
            s = self.slots.slot_next[s as usize];
        }
        false
    }

    pub(super) fn face_link_violation(&self, f: usize, v1: i32, v2: i32, ep: u32) -> bool {
        self.faces[f * 3..f * 3 + 3]
            .iter()
            .any(|&x| x != v2 && x != v1 && self.lk_stamp[x as usize] == ep)
    }

    pub(super) fn check_flipped(&self, vc: i32, vo: i32, np: Vec3d) -> bool {
        let mut s = self.slots.head[vc as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            if self.faces[f * 3] >= 0 && self.face_flipped(f, vc, vo, np) {
                return true;
            }
            s = self.slots.slot_next[s as usize];
        }
        false
    }

    pub(super) fn face_flipped(&self, f: usize, vc: i32, vo: i32, np: Vec3d) -> bool {
        let fa = self.faces[f * 3];
        let fb = self.faces[f * 3 + 1];
        let fc = self.faces[f * 3 + 2];
        if fa == vo || fb == vo || fc == vo {
            return false;
        }
        let oa = self.pos[fa as usize];
        let ob = self.pos[fb as usize];
        let oc = self.pos[fc as usize];
        let on = cross_d(sub_d(ob, oa), sub_d(oc, oa));
        let na = if fa == vc { np } else { oa };
        let nb = if fb == vc { np } else { ob };
        let nc = if fc == vc { np } else { oc };
        let nn = cross_d(sub_d(nb, na), sub_d(nc, na));
        let raw = dot_d(on, nn);
        raw < 0.0
            || raw * raw
                < DECIMATE_FLIP_DOT * DECIMATE_FLIP_DOT * squared_norm_d(on) * squared_norm_d(nn)
    }
}
