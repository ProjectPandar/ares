//! `TextureBakeDecimate.cpp`: quadric error metric decimation with crease quadrics
//! and flat-face harvesting (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_DECIMATION};
use super::math::{
    Vec3d, cast_d, cast_f, cross_d, cross_f, dot_d, norm_d, normalize_f, squared_norm_d, sub_d,
    sub_f,
};

pub const DECIMATE_FLIP_DOT: f64 = 0.2;
pub const DECIMATE_CREASE_COS: f64 = 0.5;
pub const DECIMATE_CREASE_WEIGHT: f64 = 1e4;
pub const DECIMATE_MAX_VALENCE: i32 = 64;
pub const DECIMATE_DEFAULT_HARVEST_TOL: f64 = 0.005;

pub type DecimateProgressFn<'a> = dyn FnMut(f64) -> bool + 'a;

#[derive(Clone, Debug, Default)]
pub struct DecimateResult {
    pub geometry: TriSoup,
    pub face_color: Vec<i32>,
    pub locked_over_budget: bool,
    pub target_cost_detail: bool,
}

pub struct DecimateRequest<'a, 'b> {
    pub target_triangles: usize,
    pub harvest_flat: bool,
    pub harvest_tol: f64,
    pub locked_faces: &'a [u8],
    pub on_progress: Option<&'a mut DecimateProgressFn<'b>>,
    pub face_color: &'a [i32],
}

impl Default for DecimateRequest<'_, '_> {
    fn default() -> Self {
        Self {
            target_triangles: 0,
            harvest_flat: true,
            harvest_tol: DECIMATE_DEFAULT_HARVEST_TOL,
            locked_faces: &[],
            on_progress: None,
            face_color: &[],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Quadric {
    q: [f64; 10],
}

impl Quadric {
    fn add_plane(&mut self, a: f64, b: f64, c: f64, d: f64) {
        self.q[0] += a * a;
        self.q[1] += a * b;
        self.q[2] += a * c;
        self.q[3] += a * d;
        self.q[4] += b * b;
        self.q[5] += b * c;
        self.q[6] += b * d;
        self.q[7] += c * c;
        self.q[8] += c * d;
        self.q[9] += d * d;
    }

    fn add_assign(&mut self, o: &Quadric) {
        for (slot, other) in self.q.iter_mut().zip(o.q) {
            *slot += other;
        }
    }

    fn eval(&self, x: f64, y: f64, z: f64) -> f64 {
        let q = &self.q;
        let t0 = q[0] * x * x;
        let t1 = 2.0 * q[1] * x * y;
        let t2 = 2.0 * q[2] * x * z;
        let t3 = 2.0 * q[3] * x;
        let t4 = q[4] * y * y;
        let t5 = 2.0 * q[5] * y * z;
        let t6 = 2.0 * q[6] * y;
        let t7 = q[7] * z * z;
        let t8 = 2.0 * q[8] * z;
        let t9 = q[9];
        ((((((((t0 + t1) + t2) + t3) + t4) + t5) + t6) + t7) + t8) + t9
    }
}

fn eval_sum(qs: &[Quadric], v1: i32, v2: i32, p: Vec3d) -> f64 {
    qs[v1 as usize].eval(p[0], p[1], p[2]) + qs[v2 as usize].eval(p[0], p[1], p[2])
}

fn solve_q(qs: &[Quadric], v1: i32, v2: i32, out: &mut Vec3d) -> bool {
    let a = &qs[v1 as usize].q;
    let b = &qs[v2 as usize].q;
    let a00 = a[0] + b[0];
    let a01 = a[1] + b[1];
    let a02 = a[2] + b[2];
    let a11 = a[4] + b[4];
    let a12 = a[5] + b[5];
    let a22 = a[7] + b[7];
    let b0 = -(a[3] + b[3]);
    let b1 = -(a[6] + b[6]);
    let b2 = -(a[8] + b[8]);

    let det = a00 * (a11 * a22 - a12 * a12) - a01 * (a01 * a22 - a12 * a02)
        + a02 * (a01 * a12 - a11 * a02);
    let max_el = a00
        .abs()
        .max(a01.abs())
        .max(a02.abs())
        .max(a11.abs())
        .max(a12.abs())
        .max(a22.abs());
    let threshold = max_el * max_el * max_el * 1e-10;
    if det.abs() < threshold.max(1e-30) {
        return false;
    }
    let inv = 1.0 / det;
    out[0] = inv
        * (b0 * (a11 * a22 - a12 * a12) - a01 * (b1 * a22 - a12 * b2)
            + a02 * (b1 * a12 - a11 * b2));
    out[1] = inv
        * (a00 * (b1 * a22 - a12 * b2) - b0 * (a01 * a22 - a12 * a02)
            + a02 * (a01 * b2 - b1 * a02));
    out[2] = inv
        * (a00 * (a11 * b2 - b1 * a12) - a01 * (a01 * b2 - b1 * a02)
            + b0 * (a01 * a12 - a11 * a02));
    true
}

fn face_normal_unit(pos: &[Vec3d], a: i32, b: i32, c: i32) -> Vec3d {
    let n = cross_d(
        sub_d(pos[b as usize], pos[a as usize]),
        sub_d(pos[c as usize], pos[a as usize]),
    );
    let len = norm_d(n);
    if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0; 3]
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct HeapEntry {
    cost: f64,
    v1: i32,
    v2: i32,
    ver1: u32,
    ver2: u32,
}

fn heap_push(heap: &mut Vec<HeapEntry>, value: HeapEntry) {
    let mut hole = heap.len();
    heap.push(value);
    while hole > 0 {
        let parent = (hole - 1) / 2;
        if heap[parent].cost > value.cost {
            heap[hole] = heap[parent];
            hole = parent;
        } else {
            break;
        }
    }
    heap[hole] = value;
}

fn adjust_heap(heap: &mut [HeapEntry], hole: usize, len: usize, value: HeapEntry) {
    let top = hole;
    let mut hole = hole;
    let mut second_child = hole;
    while second_child < (len - 1) / 2 {
        second_child = 2 * (second_child + 1);
        if heap[second_child].cost > heap[second_child - 1].cost {
            second_child -= 1;
        }
        heap[hole] = heap[second_child];
        hole = second_child;
    }
    if (len & 1) == 0 && second_child == (len - 2) / 2 {
        second_child = 2 * (second_child + 1);
        heap[hole] = heap[second_child - 1];
        hole = second_child - 1;
    }
    while hole > top {
        let parent = (hole - 1) / 2;
        if heap[parent].cost > value.cost {
            heap[hole] = heap[parent];
            hole = parent;
        } else {
            break;
        }
    }
    heap[hole] = value;
}

fn heap_pop(heap: &mut Vec<HeapEntry>) -> HeapEntry {
    let len = heap.len();
    if len == 1 {
        return heap.pop().unwrap();
    }
    let result = heap[0];
    let value = heap.pop().unwrap();
    adjust_heap(heap, 0, len - 1, value);
    result
}

fn make_heap(heap: &mut [HeapEntry]) {
    let len = heap.len();
    if len < 2 {
        return;
    }
    let mut parent = (len - 2) / 2;
    loop {
        let value = heap[parent];
        adjust_heap(heap, parent, len, value);
        if parent == 0 {
            break;
        }
        parent -= 1;
    }
}

struct VfSlots {
    head: Vec<i32>,
    count: Vec<i32>,
    slot_face: Vec<i32>,
    slot_vert: Vec<i32>,
    slot_next: Vec<i32>,
    slot_prev: Vec<i32>,
    face_slot: Vec<i32>,
}

impl VfSlots {
    fn link_slot(&mut self, s: i32, f: usize, v: i32) {
        self.slot_vert[s as usize] = v;
        self.slot_face[s as usize] = f as i32;
        let head = self.head[v as usize];
        self.slot_next[s as usize] = head;
        self.slot_prev[s as usize] = -1;
        if head >= 0 {
            self.slot_prev[head as usize] = s;
        }
        self.head[v as usize] = s;
        self.face_slot[s as usize] = s;
        self.count[v as usize] += 1;
    }

    fn unlink(&mut self, s: i32) {
        let p = self.slot_prev[s as usize];
        let nx = self.slot_next[s as usize];
        let v = self.slot_vert[s as usize];
        if p >= 0 {
            self.slot_next[p as usize] = nx;
        } else {
            self.head[v as usize] = nx;
        }
        if nx >= 0 {
            self.slot_prev[nx as usize] = p;
        }
        self.count[v as usize] -= 1;
    }

    fn move_slot(&mut self, s: i32, nv: i32) {
        self.unlink(s);
        self.slot_next[s as usize] = self.head[nv as usize];
        self.slot_prev[s as usize] = -1;
        if self.head[nv as usize] >= 0 {
            let h = self.head[nv as usize] as usize;
            self.slot_prev[h] = s;
        }
        self.head[nv as usize] = s;
        self.slot_vert[s as usize] = nv;
        self.count[nv as usize] += 1;
    }
}

fn empty_slots() -> VfSlots {
    VfSlots {
        head: Vec::new(),
        count: Vec::new(),
        slot_face: Vec::new(),
        slot_vert: Vec::new(),
        slot_next: Vec::new(),
        slot_prev: Vec::new(),
        face_slot: Vec::new(),
    }
}

struct EdgeRec {
    va: i32,
    vb: i32,
    f0: i32,
    f1: i32,
    count: u8,
}

fn record_edge(edges: &mut Vec<EdgeRec>, ei: i32, inserted: bool, f: usize, ends: [i32; 2]) {
    if inserted {
        edges.push(EdgeRec {
            va: ends[0],
            vb: ends[1],
            f0: f as i32,
            f1: -1,
            count: 1,
        });
        return;
    }
    let rec = &mut edges[ei as usize];
    if rec.count == 1 {
        rec.f1 = f as i32;
        rec.count = 2;
    } else {
        rec.count = 3;
    }
}

struct Decimator<'a, 'b> {
    pos: Vec<Vec3d>,
    faces: Vec<i32>,
    face_count: usize,
    locked_vert: Vec<u8>,
    quadrics: Vec<Quadric>,
    slots: VfSlots,
    active: Vec<u8>,
    version: Vec<u32>,
    nb_stamp: Vec<u32>,
    lk_stamp: Vec<u32>,
    epoch: u32,
    lk_epoch: u32,
    active_faces: usize,
    heap: Vec<HeapEntry>,
    pops: usize,
    stale_pops: usize,
    compactions: usize,
    target_triangles: usize,
    harvest_flat: bool,
    harvest_ceil: f64,
    reached_target: bool,
    target_cost_detail: bool,
    on_progress: Option<&'a mut DecimateProgressFn<'b>>,
    face_color: &'a [i32],
    locked_over_budget: bool,
}

impl Decimator<'_, '_> {
    fn is_stale(&self, e: &HeapEntry) -> bool {
        self.active[e.v1 as usize] == 0
            || self.active[e.v2 as usize] == 0
            || self.version[e.v1 as usize] != e.ver1
            || self.version[e.v2 as usize] != e.ver2
    }

    fn collapse_target(&self, v1: i32, v2: i32) -> Vec3d {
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

    fn push_edge(&mut self, v1: i32, v2: i32) {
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

    fn quadrics(&mut self) {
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

    fn creases(&mut self) {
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

    fn collect_crease_edges(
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

    fn add_crease(&mut self, er: &EdgeRec, sqrt_w: f64) {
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

    fn init_slots(&mut self) {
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

    fn seed_heap(&mut self) {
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

    fn seed_face(&mut self, face: [i32; 3], seed_seen: &mut QuantizedPointMap) {
        for (e, &va) in face.iter().enumerate() {
            let vb = face[(e + 1) % 3];
            self.seed_edge(va, vb, seed_seen);
        }
    }

    fn seed_edge(&mut self, va: i32, vb: i32, seed_seen: &mut QuantizedPointMap) {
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

    fn shared_face_count(&self, v1: i32, v2: i32) -> i32 {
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

    fn has_link_violation(&mut self, v1: i32, v2: i32, ep: u32) -> bool {
        self.stamp_link_faces(v1, ep);
        if self.mark_shared_apexes(v1, v2, ep) > 2 {
            return true;
        }
        self.link_vertex_violation(v1, v2, ep)
    }

    fn stamp_link_faces(&mut self, v1: i32, ep: u32) {
        let mut s = self.slots.head[v1 as usize];
        while s >= 0 {
            let f = self.slots.slot_face[s as usize] as usize;
            if self.faces[f * 3] >= 0 {
                self.stamp_face_link(f, v1, ep);
            }
            s = self.slots.slot_next[s as usize];
        }
    }

    fn stamp_face_link(&mut self, f: usize, v1: i32, ep: u32) {
        for &x in &self.faces[f * 3..f * 3 + 3] {
            if x != v1 {
                self.lk_stamp[x as usize] = ep;
            }
        }
    }

    fn mark_shared_apexes(&mut self, v1: i32, v2: i32, ep: u32) -> usize {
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

    fn mark_shared_face(&mut self, f: usize, v1: i32, v2: i32, ep: u32) -> usize {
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

    fn link_vertex_violation(&self, v1: i32, v2: i32, ep: u32) -> bool {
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

    fn face_link_violation(&self, f: usize, v1: i32, v2: i32, ep: u32) -> bool {
        self.faces[f * 3..f * 3 + 3]
            .iter()
            .any(|&x| x != v2 && x != v1 && self.lk_stamp[x as usize] == ep)
    }

    fn check_flipped(&self, vc: i32, vo: i32, np: Vec3d) -> bool {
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

    fn face_flipped(&self, f: usize, vc: i32, vo: i32, np: Vec3d) -> bool {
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

    fn prepare_collapse(&mut self, top: &HeapEntry) -> Option<Vec3d> {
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

    fn apply_collapse(&mut self, v1: i32, v2: i32, target: Vec3d) {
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

    fn rewrite_face(&mut self, f: usize, s: i32, v1: i32, v2: i32) {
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

    fn drop_degenerate_face(&mut self, f: usize) {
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

    fn push_neighbor_edges(&mut self, v1: i32) {
        let mut sv = self.slots.head[v1 as usize];
        while sv >= 0 {
            let f = self.slots.slot_face[sv as usize] as usize;
            if self.faces[f * 3] >= 0 {
                self.push_face_neighbors(f, v1);
            }
            sv = self.slots.slot_next[sv as usize];
        }
    }

    fn push_face_neighbors(&mut self, f: usize, v1: i32) {
        let face = [
            self.faces[f * 3],
            self.faces[f * 3 + 1],
            self.faces[f * 3 + 2],
        ];
        for &nb in &face {
            self.push_neighbor_edge(v1, nb);
        }
    }

    fn push_neighbor_edge(&mut self, v1: i32, nb: i32) {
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

    fn maybe_compact(&mut self) {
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

    fn target_reached(&mut self) -> bool {
        if self.active_faces > self.target_triangles {
            return true;
        }
        if !self.harvest_flat {
            return false;
        }
        self.reached_target = true;
        true
    }

    fn report_progress(&mut self, p: f64, last_progress: &mut f64) -> bool {
        if !(p - *last_progress > 0.005 || (self.pops & 0x3fff) == 0) {
            return true;
        }
        *last_progress = p;
        self.on_progress.as_mut().is_none_or(|callback| callback(p))
    }

    fn run_loop(&mut self) {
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

    fn finish(self) -> DecimateResult {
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

pub fn decimate(geometry: &TriSoup, request: DecimateRequest<'_, '_>) -> DecimateResult {
    let n = geometry.pos.len();
    if n < 3 {
        return DecimateResult {
            geometry: geometry.clone(),
            ..DecimateResult::default()
        };
    }
    let mut vert_map = QuantizedPointMap::new(WELD_GRID_DECIMATION, n.min(1 << 22));
    let mut pos: Vec<Vec3d> = Vec::new();
    let mut remap = vec![0i32; n];
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (idx, inserted) = vert_map.get_or_insert(p, pos.len() as i32);
        if inserted {
            pos.push(cast_d(p));
        }
        remap[i] = idx;
    }
    let vert_count = pos.len();
    let face_count = n / 3;
    let faces = remap[..face_count * 3].to_vec();
    if face_count <= request.target_triangles && !request.harvest_flat {
        return DecimateResult {
            geometry: geometry.clone(),
            ..DecimateResult::default()
        };
    }
    let mut locked_vert: Vec<u8> = Vec::new();
    let mut locked_face_count = 0usize;
    if !request.locked_faces.is_empty() {
        locked_vert = vec![0u8; vert_count];
        for (f, &locked) in request.locked_faces.iter().take(face_count).enumerate() {
            if locked == 0 {
                continue;
            }
            locked_face_count += 1;
            for &v in &faces[f * 3..f * 3 + 3] {
                locked_vert[v as usize] = 1;
            }
        }
    }
    let locked_over_budget = !locked_vert.is_empty()
        && face_count > request.target_triangles
        && locked_face_count >= request.target_triangles;
    if locked_over_budget && !request.harvest_flat {
        return DecimateResult {
            geometry: geometry.clone(),
            locked_over_budget: true,
            ..DecimateResult::default()
        };
    }
    let mut state = Decimator {
        pos,
        faces,
        face_count,
        locked_vert,
        quadrics: vec![Quadric::default(); vert_count],
        slots: empty_slots(),
        active: vec![1u8; vert_count],
        version: vec![0u32; vert_count],
        nb_stamp: vec![0u32; vert_count],
        lk_stamp: vec![0u32; vert_count],
        epoch: 1,
        lk_epoch: 1,
        active_faces: face_count,
        heap: Vec::with_capacity(face_count * 3),
        pops: 0,
        stale_pops: 0,
        compactions: 0,
        target_triangles: request.target_triangles,
        harvest_flat: request.harvest_flat,
        harvest_ceil: request.harvest_tol * request.harvest_tol,
        reached_target: locked_over_budget,
        target_cost_detail: false,
        on_progress: request.on_progress,
        face_color: request.face_color,
        locked_over_budget,
    };
    state.quadrics();
    state.creases();
    state.init_slots();
    state.seed_heap();
    state.run_loop();
    state.finish()
}
