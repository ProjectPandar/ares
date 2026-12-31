//! Collapse validation, application and heap loop (`TextureBakeDecimate.cpp:300-570`).

use super::super::index::TriSoup;
use super::super::math::{Vec3d, cast_d, cast_f, cross_f, normalize_f, sub_f};
use super::heap::{HeapEntry, heap_pop, make_heap};
use super::state::Decimator;
use super::{DECIMATE_MAX_VALENCE, DecimateResult};

impl Decimator<'_, '_> {
    pub(super) fn prepare_collapse(&mut self, top: &HeapEntry) -> Option<Vec3d> {
        let v1 = top.v1;
        let v2 = top.v2;
        if self.slots.count[v1 as usize] + self.slots.count[v2 as usize] - 4 > DECIMATE_MAX_VALENCE
        {
            return None;
        }
        if self.shared_face_count(v1, v2) < 2 {
            return None;
        }
        self.lk_epoch += 2;
        if self.has_link_violation(v1, v2, self.lk_epoch) {
            return None;
        }
        let raw = self.collapse_target(v1, v2);
        let target = cast_d(cast_f(raw));
        if self.check_flipped(v1, v2, target) || self.check_flipped(v2, v1, target) {
            return None;
        }
        if !self.reached_target && top.cost > self.harvest_ceil {
            self.target_cost_detail = true;
        }
        Some(target)
    }

    pub(super) fn apply_collapse(&mut self, v1: i32, v2: i32, target: Vec3d) {
        self.pos[v1 as usize] = target;
        let q2 = self.quadrics[v2 as usize];
        self.quadrics[v1 as usize].add_assign(&q2);
        self.version[v1 as usize] += 1;
        let mut s = self.slots.head[v2 as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            let next = self.slots.slot_next[s as usize];
            if self.faces[f * 3] >= 0 {
                self.rewrite_face(f, s, v1, v2);
            }
            s = next;
        }
        self.active[v2 as usize] = 0;
        self.epoch += 1;
        self.push_neighbor_edges(v1);
    }

    pub(super) fn rewrite_face(&mut self, f: usize, s: i32, v1: i32, v2: i32) {
        for slot in &mut self.faces[f * 3..f * 3 + 3] {
            if *slot == v2 {
                *slot = v1;
                break;
            }
        }
        let fa = self.faces[f * 3];
        let fb = self.faces[f * 3 + 1];
        let fc = self.faces[f * 3 + 2];
        if fa == fb || fb == fc || fa == fc {
            self.drop_degenerate_face(f);
        } else {
            self.slots.move_slot(s, v1);
        }
    }

    pub(super) fn drop_degenerate_face(&mut self, f: usize) {
        for k in 0..3 {
            let sk = self.slots.face_slot[f * 3 + k];
            if sk >= 0 {
                self.slots.unlink(sk);
                self.slots.face_slot[f * 3 + k] = -1;
            }
        }
        self.faces[f * 3..f * 3 + 3].fill(-1);
        self.active_faces -= 1;
    }

    pub(super) fn push_neighbor_edges(&mut self, v1: i32) {
        let mut sv = self.slots.head[v1 as usize];
        while sv >= 0 {
            let f = self.slots.slot_face[sv as usize] as usize;
            if self.faces[f * 3] >= 0 {
                self.push_face_neighbors(f, v1);
            }
            sv = self.slots.slot_next[sv as usize];
        }
    }

    pub(super) fn push_face_neighbors(&mut self, f: usize, v1: i32) {
        let face = [
            self.faces[f * 3],
            self.faces[f * 3 + 1],
            self.faces[f * 3 + 2],
        ];
        for &nb in &face {
            self.push_neighbor_edge(v1, nb);
        }
    }

    pub(super) fn push_neighbor_edge(&mut self, v1: i32, nb: i32) {
        if nb == v1 || self.nb_stamp[nb as usize] == self.epoch {
            return;
        }
        self.nb_stamp[nb as usize] = self.epoch;
        if self.active[nb as usize] != 0
            && (self.locked_vert.is_empty() || self.locked_vert[nb as usize] == 0)
        {
            self.push_edge(v1, nb);
        }
    }

    pub(super) fn maybe_compact(&mut self) {
        if self.heap.len() < (1usize << 16).max(self.active_faces * 3) {
            return;
        }
        let (active, version) = (&self.active, &self.version);
        self.heap.retain(|e| {
            active[e.v1 as usize] != 0
                && active[e.v2 as usize] != 0
                && version[e.v1 as usize] == e.ver1
                && version[e.v2 as usize] == e.ver2
        });
        make_heap(&mut self.heap);
        self.compactions += 1;
    }

    pub(super) fn target_reached(&mut self) -> bool {
        if self.active_faces > self.target_triangles {
            return true;
        }
        if !self.harvest_flat {
            return false;
        }
        self.reached_target = true;
        true
    }

    pub(super) fn report_progress(&mut self, p: f64, last_progress: &mut f64) -> bool {
        if !(p - *last_progress > 0.005 || (self.pops & 0x3fff) == 0) {
            return true;
        }
        *last_progress = p;
        self.on_progress.as_mut().is_none_or(|callback| callback(p))
    }

    pub(super) fn run_loop(&mut self) {
        let init_faces = self.active_faces;
        let to_remove = 1usize.max(if init_faces > self.target_triangles {
            init_faces - self.target_triangles
        } else {
            init_faces
        });
        let mut last_progress = 0.0f64;
        while !self.heap.is_empty() {
            if !self.target_reached() {
                break;
            }
            let top = heap_pop(&mut self.heap);
            self.pops += 1;
            let p = (1.0f64).min((init_faces - self.active_faces) as f64 / to_remove as f64);
            if !self.report_progress(p, &mut last_progress) {
                break;
            }
            if self.reached_target && top.cost > self.harvest_ceil {
                break;
            }
            if self.is_stale(&top) {
                self.stale_pops += 1;
                continue;
            }
            let Some(target) = self.prepare_collapse(&top) else {
                continue;
            };
            self.apply_collapse(top.v1, top.v2, target);
            self.maybe_compact();
        }
        let _ = (self.pops, self.stale_pops, self.compactions);
    }

    pub(super) fn finish(self) -> DecimateResult {
        let mut result = DecimateResult {
            geometry: TriSoup {
                pos: Vec::new(),
                nrm: Vec::new(),
                exclude_weight: Vec::new(),
            },
            face_color: Vec::new(),
            locked_over_budget: self.locked_over_budget,
            target_cost_detail: self.target_cost_detail,
        };
        let out = &mut result.geometry;
        if !self.face_color.is_empty() {
            result.face_color.reserve(self.active_faces);
        }
        for (f, face) in self.faces.as_chunks::<3>().0.iter().enumerate() {
            if face[0] < 0 {
                continue;
            }
            if !self.face_color.is_empty() {
                result
                    .face_color
                    .push(self.face_color.get(f).copied().unwrap_or(-1));
            }
            let a = cast_f(self.pos[face[0] as usize]);
            let b = cast_f(self.pos[face[1] as usize]);
            let c = cast_f(self.pos[face[2] as usize]);
            let nrm = normalize_f(cross_f(sub_f(b, a), sub_f(c, a)));
            out.pos.extend_from_slice(&[a, b, c]);
            out.nrm.extend_from_slice(&[nrm, nrm, nrm]);
        }
        result
    }
}
