//! `TextureBakeDecimate.cpp`: quadric error metric decimation with crease quadrics
//! and flat-face harvesting (`3c88cf76` v2.5.5).

use std::collections::HashMap;

use super::index::{TriSoup, WELD_GRID_DECIMATION};
use super::math::{
    Vec3d, Vec3f, cast_d, cast_f, cross_d, cross_f, dot_d, norm_d, normalize_f, squared_norm_d,
    sub_d, sub_f,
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
        for i in 0..10 {
            self.q[i] += o.q[i];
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
            let h = self.head[nv as usize];
            self.slot_prev[h as usize] = s;
        }
        self.head[nv as usize] = s;
        self.slot_vert[s as usize] = nv;
        self.count[nv as usize] += 1;
    }
}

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

#[expect(
    clippy::excessive_nesting,
    clippy::too_many_arguments,
    reason = "port of the decimation heap and collapse loop in TextureBakeDecimate.cpp"
)]
pub fn decimate(
    geometry: &TriSoup,
    target_triangles: usize,
    harvest_flat: bool,
    harvest_tol: f64,
    locked_faces: &[u8],
    mut on_progress: Option<&mut DecimateProgressFn<'_>>,
    face_color: &[i32],
) -> DecimateResult {
    let mut result = DecimateResult::default();
    let n = geometry.pos.len();
    if n < 3 {
        result.geometry = geometry.clone();
        return result;
    }
    let mut vert_map: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut pos: Vec<Vec3d> = Vec::new();
    let mut remap = vec![0i32; n];
    for i in 0..n {
        let key = point_key(geometry.pos[i], WELD_GRID_DECIMATION);
        let inserted = !vert_map.contains_key(&key);
        let idx = *vert_map.entry(key).or_insert(pos.len() as i32);
        if inserted {
            pos.push(cast_d(geometry.pos[i]));
        }
        remap[i] = idx;
    }
    let vert_count = pos.len();
    let face_count = n / 3;
    let mut faces = vec![0i32; face_count * 3];
    faces.copy_from_slice(&remap[..face_count * 3]);

    if face_count <= target_triangles && !harvest_flat {
        result.geometry = geometry.clone();
        return result;
    }

    let mut locked_vert: Vec<u8> = Vec::new();
    let mut locked_face_count = 0usize;
    if !locked_faces.is_empty() {
        locked_vert = vec![0u8; vert_count];
        for f in 0..face_count.min(locked_faces.len()) {
            if locked_faces[f] == 0 {
                continue;
            }
            locked_face_count += 1;
            for k in 0..3 {
                locked_vert[faces[f * 3 + k] as usize] = 1;
            }
        }
    }
    let locked_over_budget = !locked_vert.is_empty()
        && face_count > target_triangles
        && locked_face_count >= target_triangles;
    result.locked_over_budget = locked_over_budget;
    if locked_over_budget && !harvest_flat {
        result.geometry = geometry.clone();
        return result;
    }

    let mut quadrics = vec![Quadric::default(); vert_count];
    {
        let mut planes = vec![[0.0f64; 4]; face_count];
        for f in 0..face_count {
            let a = faces[f * 3];
            if a < 0 {
                continue;
            }
            let b = faces[f * 3 + 1];
            let c = faces[f * 3 + 2];
            let nrm = face_normal_unit(&pos, a, b, c);
            if nrm[0] == 0.0 && nrm[1] == 0.0 && nrm[2] == 0.0 {
                continue;
            }
            planes[f] = [nrm[0], nrm[1], nrm[2], -dot_d(nrm, pos[a as usize])];
        }
        for f in 0..face_count {
            let pl = planes[f];
            if pl[0] == 0.0 && pl[1] == 0.0 && pl[2] == 0.0 {
                continue;
            }
            for k in 0..3 {
                quadrics[faces[f * 3 + k] as usize].add_plane(pl[0], pl[1], pl[2], pl[3]);
            }
        }
    }

    {
        struct EdgeRec {
            va: i32,
            vb: i32,
            f0: i32,
            f1: i32,
            count: u8,
        }
        let mut edges: Vec<EdgeRec> = Vec::new();
        let mut edge_idx: HashMap<(i64, i64, i64), i32> = HashMap::new();
        for f in 0..face_count {
            if faces[f * 3] < 0 {
                continue;
            }
            for e in 0..3 {
                let va = faces[f * 3 + e];
                let vb = faces[f * 3 + (e + 1) % 3];
                let lo = va.min(vb);
                let hi = va.max(vb);
                let key = (i64::from(lo), i64::from(hi), 0);
                let inserted = !edge_idx.contains_key(&key);
                let ei = *edge_idx.entry(key).or_insert(edges.len() as i32);
                if inserted {
                    edges.push(EdgeRec {
                        va: lo,
                        vb: hi,
                        f0: f as i32,
                        f1: -1,
                        count: 1,
                    });
                } else {
                    let rec = &mut edges[ei as usize];
                    if rec.count == 1 {
                        rec.f1 = f as i32;
                        rec.count = 2;
                    } else {
                        rec.count = 3;
                    }
                }
            }
        }
        let sqrt_w = DECIMATE_CREASE_WEIGHT.sqrt();
        for er in &edges {
            if er.count != 2 {
                continue;
            }
            let f0 = er.f0 as usize;
            let f1 = er.f1 as usize;
            let n0 = face_normal_unit(&pos, faces[f0 * 3], faces[f0 * 3 + 1], faces[f0 * 3 + 2]);
            let n1 = face_normal_unit(&pos, faces[f1 * 3], faces[f1 * 3 + 1], faces[f1 * 3 + 2]);
            let color_edge = face_color.len() > f0.max(f1) && face_color[f0] != face_color[f1];
            if !color_edge && dot_d(n0, n1) >= DECIMATE_CREASE_COS {
                continue;
            }
            let e = sub_d(pos[er.vb as usize], pos[er.va as usize]);
            let elen = norm_d(e);
            if elen <= 0.0 {
                continue;
            }
            let ed = [e[0] / elen, e[1] / elen, e[2] / elen];
            for fn_v in [n0, n1] {
                let pn = cross_d(fn_v, ed);
                let plen = norm_d(pn);
                if plen < 1e-10 {
                    continue;
                }
                let pn = [pn[0] / plen, pn[1] / plen, pn[2] / plen];
                let d = -dot_d(pn, pos[er.va as usize]);
                for v in [er.va, er.vb] {
                    quadrics[v as usize].add_plane(
                        pn[0] * sqrt_w,
                        pn[1] * sqrt_w,
                        pn[2] * sqrt_w,
                        d * sqrt_w,
                    );
                }
            }
        }
    }

    let s_count = face_count * 3;
    let mut slots = VfSlots {
        head: vec![-1; vert_count],
        count: vec![0; vert_count],
        slot_face: vec![0; s_count],
        slot_vert: vec![0; s_count],
        slot_next: vec![-1; s_count],
        slot_prev: vec![-1; s_count],
        face_slot: vec![-1; s_count],
    };
    for f in 0..face_count {
        for k in 0..3 {
            let s = f * 3 + k;
            let v = faces[s];
            slots.slot_face[s] = f as i32;
            slots.slot_vert[s] = v;
            slots.slot_next[s] = slots.head[v as usize];
            slots.slot_prev[s] = -1;
            if slots.head[v as usize] >= 0 {
                let h = slots.head[v as usize];
                slots.slot_prev[h as usize] = s as i32;
            }
            slots.head[v as usize] = s as i32;
            slots.face_slot[s] = s as i32;
            slots.count[v as usize] += 1;
        }
    }

    let mut active = vec![1u8; vert_count];
    let mut version = vec![0u32; vert_count];
    let mut nb_stamp = vec![0u32; vert_count];
    let mut lk_stamp = vec![0u32; vert_count];
    let mut epoch = 1u32;
    let mut lk_epoch = 1u32;
    let mut active_faces = face_count;

    let mut heap: Vec<HeapEntry> = Vec::with_capacity(face_count * 3);
    let mut pops = 0usize;
    let mut stale_pops = 0usize;
    let mut compactions = 0usize;

    let is_stale = |e: &HeapEntry, active: &[u8], version: &[u32]| -> bool {
        active[e.v1 as usize] == 0
            || active[e.v2 as usize] == 0
            || version[e.v1 as usize] != e.ver1
            || version[e.v2 as usize] != e.ver2
    };

    let collapse_target = |quadrics: &[Quadric], pos: &[Vec3d], v1: i32, v2: i32| -> Vec3d {
        let mut p = [0.0; 3];
        if !solve_q(quadrics, v1, v2, &mut p) {
            let mid = [
                (pos[v1 as usize][0] + pos[v2 as usize][0]) * 0.5,
                (pos[v1 as usize][1] + pos[v2 as usize][1]) * 0.5,
                (pos[v1 as usize][2] + pos[v2 as usize][2]) * 0.5,
            ];
            let e1 = eval_sum(quadrics, v1, v2, pos[v1 as usize]);
            let e2 = eval_sum(quadrics, v1, v2, pos[v2 as usize]);
            let em = eval_sum(quadrics, v1, v2, mid);
            let emin = e1.min(e2).min(em);
            let etol = emin * 1e-2 + 1e-12;
            if em <= emin + etol {
                p = mid;
            } else if e1 <= e2 {
                p = pos[v1 as usize];
            } else {
                p = pos[v2 as usize];
            }
        }
        p
    };

    let push_edge = |heap: &mut Vec<HeapEntry>,
                     quadrics: &[Quadric],
                     pos: &[Vec3d],
                     version: &[u32],
                     v1: i32,
                     v2: i32| {
        let p = collapse_target(quadrics, pos, v1, v2);
        let len2 = squared_norm_d(sub_d(pos[v2 as usize], pos[v1 as usize]));
        heap_push(
            heap,
            HeapEntry {
                cost: eval_sum(quadrics, v1, v2, p) + len2 * 1e-8,
                v1,
                v2,
                ver1: version[v1 as usize],
                ver2: version[v2 as usize],
            },
        );
    };

    {
        let mut seed_seen: HashMap<(i64, i64, i64), i32> = HashMap::new();
        for f in 0..face_count {
            if faces[f * 3] < 0 {
                continue;
            }
            for e in 0..3 {
                let va = faces[f * 3 + e];
                let vb = faces[f * 3 + (e + 1) % 3];
                if !locked_vert.is_empty()
                    && (locked_vert[va as usize] != 0 || locked_vert[vb as usize] != 0)
                {
                    continue;
                }
                let key = (i64::from(va.min(vb)), i64::from(va.max(vb)), 0);
                if let std::collections::hash_map::Entry::Vacant(entry) = seed_seen.entry(key) {
                    entry.insert(1);
                    push_edge(&mut heap, &quadrics, &pos, &version, va, vb);
                }
            }
        }
    }

    let shared_face_count = |slots: &VfSlots, faces: &[i32], v1: i32, v2: i32| -> i32 {
        let mut count = 0;
        let mut s = slots.head[v1 as usize];
        while s >= 0 {
            let f = slots.slot_face[s as usize];
            if faces[f as usize * 3] >= 0 {
                for k in 0..3 {
                    if faces[f as usize * 3 + k] == v2 {
                        count += 1;
                        if count >= 2 {
                            return 2;
                        }
                        break;
                    }
                }
            }
            s = slots.slot_next[s as usize];
        }
        count
    };

    let has_link_violation =
        |slots: &VfSlots, faces: &[i32], lk_stamp: &mut [u32], v1: i32, v2: i32, ep: u32| -> bool {
            let mut s = slots.head[v1 as usize];
            while s >= 0 {
                let f = slots.slot_face[s as usize] as usize;
                if faces[f * 3] >= 0 {
                    for k in 0..3 {
                        let x = faces[f * 3 + k];
                        if x != v1 {
                            lk_stamp[x as usize] = ep;
                        }
                    }
                }
                s = slots.slot_next[s as usize];
            }
            let mut shared = 0;
            let mut s = slots.head[v1 as usize];
            while s >= 0 {
                let f = slots.slot_face[s as usize] as usize;
                if faces[f * 3] >= 0 {
                    let a = faces[f * 3];
                    let b = faces[f * 3 + 1];
                    let c = faces[f * 3 + 2];
                    if a == v2 || b == v2 || c == v2 {
                        shared += 1;
                        let apex = if a != v1 && a != v2 {
                            a
                        } else if b != v1 && b != v2 {
                            b
                        } else {
                            c
                        };
                        lk_stamp[apex as usize] = ep + 1;
                    }
                }
                s = slots.slot_next[s as usize];
            }
            if shared > 2 {
                return true;
            }
            let mut s = slots.head[v2 as usize];
            while s >= 0 {
                let f = slots.slot_face[s as usize] as usize;
                if faces[f * 3] >= 0 {
                    for k in 0..3 {
                        let x = faces[f * 3 + k];
                        if x != v2 && x != v1 && lk_stamp[x as usize] == ep {
                            return true;
                        }
                    }
                }
                s = slots.slot_next[s as usize];
            }
            false
        };

    let check_flipped =
        |slots: &VfSlots, faces: &[i32], pos: &[Vec3d], vc: i32, vo: i32, np: Vec3d| -> bool {
            let mut s = slots.head[vc as usize];
            while s >= 0 {
                let f = slots.slot_face[s as usize] as usize;
                if faces[f * 3] >= 0 {
                    let fa = faces[f * 3];
                    let fb = faces[f * 3 + 1];
                    let fc = faces[f * 3 + 2];
                    if fa != vo && fb != vo && fc != vo {
                        let oa = pos[fa as usize];
                        let ob = pos[fb as usize];
                        let oc = pos[fc as usize];
                        let on = cross_d(sub_d(ob, oa), sub_d(oc, oa));
                        let na = if fa == vc { np } else { oa };
                        let nb = if fb == vc { np } else { ob };
                        let nc = if fc == vc { np } else { oc };
                        let nn = cross_d(sub_d(nb, na), sub_d(nc, na));
                        let raw = dot_d(on, nn);
                        if raw < 0.0 {
                            return true;
                        }
                        if raw * raw
                            < DECIMATE_FLIP_DOT
                                * DECIMATE_FLIP_DOT
                                * squared_norm_d(on)
                                * squared_norm_d(nn)
                        {
                            return true;
                        }
                    }
                }
                s = slots.slot_next[s as usize];
            }
            false
        };

    let init_faces = active_faces;
    let to_remove = 1usize.max(if init_faces > target_triangles {
        init_faces - target_triangles
    } else {
        init_faces
    });
    let harvest_ceil = harvest_tol * harvest_tol;
    let mut reached_target = locked_over_budget;
    let mut last_progress = 0.0f64;

    while !heap.is_empty() {
        if active_faces <= target_triangles {
            if !harvest_flat {
                break;
            }
            reached_target = true;
        }
        let top = heap_pop(&mut heap);
        pops += 1;
        if let Some(callback) = on_progress.as_mut() {
            let p = (1.0f64).min((init_faces - active_faces) as f64 / to_remove as f64);
            if p - last_progress > 0.005 || (pops & 0x3fff) == 0 {
                last_progress = p;
                if !callback(p) {
                    break;
                }
            }
        }
        if reached_target && top.cost > harvest_ceil {
            break;
        }
        let v1 = top.v1;
        let v2 = top.v2;
        if is_stale(&top, &active, &version) {
            stale_pops += 1;
            continue;
        }
        if slots.count[v1 as usize] + slots.count[v2 as usize] - 4 > DECIMATE_MAX_VALENCE {
            continue;
        }
        if shared_face_count(&slots, &faces, v1, v2) < 2 {
            continue;
        }
        lk_epoch += 2;
        if has_link_violation(&slots, &faces, &mut lk_stamp, v1, v2, lk_epoch) {
            continue;
        }
        let raw_target = collapse_target(&quadrics, &pos, v1, v2);
        let target = cast_d(cast_f(raw_target));
        if check_flipped(&slots, &faces, &pos, v1, v2, target)
            || check_flipped(&slots, &faces, &pos, v2, v1, target)
        {
            continue;
        }
        if !reached_target && top.cost > harvest_ceil {
            result.target_cost_detail = true;
        }

        pos[v1 as usize] = target;
        let q2 = quadrics[v2 as usize];
        quadrics[v1 as usize].add_assign(&q2);
        version[v1 as usize] += 1;

        let mut s = slots.head[v2 as usize];
        while s >= 0 {
            let f = slots.slot_face[s as usize] as usize;
            let s_next = slots.slot_next[s as usize];
            if faces[f * 3] >= 0 {
                for k in 0..3 {
                    if faces[f * 3 + k] == v2 {
                        faces[f * 3 + k] = v1;
                        break;
                    }
                }
                let fa = faces[f * 3];
                let fb = faces[f * 3 + 1];
                let fc = faces[f * 3 + 2];
                if fa == fb || fb == fc || fa == fc {
                    for k in 0..3 {
                        let sk = slots.face_slot[f * 3 + k];
                        if sk >= 0 {
                            slots.unlink(sk);
                            slots.face_slot[f * 3 + k] = -1;
                        }
                    }
                    faces[f * 3] = -1;
                    faces[f * 3 + 1] = -1;
                    faces[f * 3 + 2] = -1;
                    active_faces -= 1;
                } else {
                    slots.move_slot(s, v1);
                }
            }
            s = s_next;
        }
        active[v2 as usize] = 0;

        epoch += 1;
        let mut sv = slots.head[v1 as usize];
        while sv >= 0 {
            let f = slots.slot_face[sv as usize] as usize;
            if faces[f * 3] >= 0 {
                for k in 0..3 {
                    let nb = faces[f * 3 + k];
                    if nb == v1 || nb_stamp[nb as usize] == epoch {
                        continue;
                    }
                    nb_stamp[nb as usize] = epoch;
                    if active[nb as usize] != 0
                        && (locked_vert.is_empty() || locked_vert[nb as usize] == 0)
                    {
                        push_edge(&mut heap, &quadrics, &pos, &version, v1, nb);
                    }
                }
            }
            sv = slots.slot_next[sv as usize];
        }
        if heap.len() >= (1usize << 16).max(active_faces * 3) {
            heap.retain(|e| !is_stale(e, &active, &version));
            make_heap(&mut heap);
            compactions += 1;
        }
    }
    let _ = (pops, stale_pops, compactions);

    let out = &mut result.geometry;
    if !face_color.is_empty() {
        result.face_color.reserve(active_faces);
    }
    for f in 0..face_count {
        if faces[f * 3] < 0 {
            continue;
        }
        if !face_color.is_empty() {
            result.face_color.push(if f < face_color.len() {
                face_color[f]
            } else {
                -1
            });
        }
        let a = cast_f(pos[faces[f * 3] as usize]);
        let b = cast_f(pos[faces[f * 3 + 1] as usize]);
        let c = cast_f(pos[faces[f * 3 + 2] as usize]);
        let nrm = normalize_f(cross_f(sub_f(b, a), sub_f(c, a)));
        out.pos.extend_from_slice(&[a, b, c]);
        out.nrm.extend_from_slice(&[nrm, nrm, nrm]);
    }
    result
}
