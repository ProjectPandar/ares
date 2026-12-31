//! `TextureBakeFlip.cpp`: data-dependent edge flipping (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::math::{Vec3f, add_f, cross_f, dot_f, norm_f, normalize_f, scale_f, sub_f};

#[derive(Clone, Debug)]
pub struct FlipSettings {
    pub passes: i32,
    pub min_gain_fraction: f64,
    pub min_planar_cos: f64,
}

impl Default for FlipSettings {
    fn default() -> Self {
        Self {
            passes: 3,
            min_gain_fraction: 0.02,
            min_planar_cos: 0.985,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FlipResult {
    pub geometry: TriSoup,
    pub face_parent_id: Vec<i32>,
    pub flipped: usize,
}

#[derive(Clone, Copy)]
struct Candidate {
    t1: u32,
    t2: u32,
    k1: u8,
    k2: u8,
    gain: f32,
}

#[derive(Clone, Copy)]
struct HalfEdge {
    key: u64,
    corner: u32,
}

fn collect_half_edges(tri: &[[i32; 3]]) -> Vec<HalfEdge> {
    let mut half = Vec::with_capacity(tri.len() * 3);
    for (t, face) in tri.iter().enumerate() {
        for (k, &from) in face.iter().enumerate() {
            let to = face[(k + 1) % 3];
            if from != to {
                let lo = from.min(to) as u32;
                let hi = from.max(to) as u32;
                half.push(HalfEdge {
                    key: (u64::from(lo) << 32) | u64::from(hi),
                    corner: (t * 3 + k) as u32,
                });
            }
        }
    }
    half.sort_by(|x, y| {
        if x.key != y.key {
            x.key.cmp(&y.key)
        } else {
            x.corner.cmp(&y.corner)
        }
    });
    half
}

fn half_run_end(half: &[HalfEdge], i: usize) -> usize {
    let mut j = i + 1;
    while j < half.len() && half[j].key == half[i].key {
        j += 1;
    }
    j
}

struct FlipState<'a> {
    pos: Vec<Vec3f>,
    tri: Vec<[i32; 3]>,
    fixed: Vec<u8>,
    nrm: Vec<Vec3f>,
    face_n: Vec<Vec3f>,
    h: Vec<f32>,
    parent: &'a [i32],
    min_gain: f32,
    planar: f32,
}

impl FlipState<'_> {
    fn rebuild_normals(&mut self) {
        self.nrm.fill([0.0; 3]);
        for (t, tri) in self.tri.iter().enumerate() {
            let a = self.pos[tri[0] as usize];
            let fn_v = cross_f(
                sub_f(self.pos[tri[1] as usize], a),
                sub_f(self.pos[tri[2] as usize], a),
            );
            self.face_n[t] = fn_v;
            for &vertex in tri {
                let n = &mut self.nrm[vertex as usize];
                n[0] += fn_v[0];
                n[1] += fn_v[1];
                n[2] += fn_v[2];
            }
        }
        for n in &mut self.nrm {
            let l = norm_f(*n);
            *n = if l > 0.0 {
                [n[0] / l, n[1] / l, n[2] / l]
            } else {
                [0.0, 0.0, 1.0]
            };
        }
    }

    fn mid_error(
        &self,
        u: i32,
        w: i32,
        quad_n: Vec3f,
        sample: &impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    ) -> f32 {
        let p = scale_f(add_f(self.pos[u as usize], self.pos[w as usize]), 0.5);
        let mut n = add_f(self.nrm[u as usize], self.nrm[w as usize]);
        let l = norm_f(n);
        n = if l > 0.0 {
            [n[0] / l, n[1] / l, n[2] / l]
        } else {
            quad_n
        };
        (sample(p, n, n) - 0.5 * (self.h[u as usize] + self.h[w as usize])).abs()
    }

    fn candidate(
        &self,
        c1: u32,
        c2: u32,
        sample: &impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    ) -> Option<Candidate> {
        let t1 = (c1 / 3) as usize;
        let t2 = (c2 / 3) as usize;
        let k1 = (c1 % 3) as usize;
        let k2 = (c2 % 3) as usize;
        if self.fixed[t1] != 0 || self.fixed[t2] != 0 {
            return None;
        }
        if !self.parent.is_empty() && self.parent[t1] != self.parent[t2] {
            return None;
        }
        let a = self.tri[t1][k1];
        let c = self.tri[t1][(k1 + 1) % 3];
        let b = self.tri[t1][(k1 + 2) % 3];
        let d = self.tri[t2][(k2 + 2) % 3];
        if b == d {
            return None;
        }
        let corners = [a, b, c, d].map(|v| self.h[v as usize]);
        let hmin = corners.into_iter().fold(f32::MAX, f32::min);
        let hmax = corners.into_iter().fold(f32::MIN, f32::max);
        if hmax - hmin < self.min_gain {
            return None;
        }
        let n1 = self.face_n[t1];
        let n2 = self.face_n[t2];
        let l1 = norm_f(n1);
        let l2 = norm_f(n2);
        if l1 <= 0.0 || l2 <= 0.0 || dot_f(n1, n2) < self.planar * l1 * l2 {
            return None;
        }
        let quad_n = normalize_f(add_f(n1, n2));
        let pa = self.pos[a as usize];
        let pb = self.pos[b as usize];
        let pc = self.pos[c as usize];
        let pd = self.pos[d as usize];
        let m1 = cross_f(sub_f(pd, pa), sub_f(pb, pa));
        let m2 = cross_f(sub_f(pc, pd), sub_f(pb, pd));
        let area_old = l1 + l2;
        let area_new = dot_f(m1, quad_n) + dot_f(m2, quad_n);
        let min_part = 0.05 * area_old;
        if dot_f(m1, quad_n) < min_part || dot_f(m2, quad_n) < min_part {
            return None;
        }
        if (area_new - area_old).abs() > 0.02 * area_old {
            return None;
        }
        let gain = self.mid_error(a, c, quad_n, sample) - self.mid_error(b, d, quad_n, sample);
        if gain < self.min_gain {
            return None;
        }
        Some(Candidate {
            t1: t1 as u32,
            t2: t2 as u32,
            k1: k1 as u8,
            k2: k2 as u8,
            gain,
        })
    }

    fn edges(&self) -> Vec<(u32, u32)> {
        let half = collect_half_edges(&self.tri);
        let mut edges = Vec::with_capacity(half.len() / 2);
        let mut i = 0usize;
        while i < half.len() {
            let j = half_run_end(&half, i);
            if let Some(edge) = self.edge_from_pair(&half, i, j) {
                edges.push(edge);
            }
            i = j;
        }
        edges
    }

    fn edge_from_pair(&self, half: &[HalfEdge], i: usize, j: usize) -> Option<(u32, u32)> {
        if j - i != 2 {
            return None;
        }
        let c1 = half[i].corner;
        let c2 = half[i + 1].corner;
        let f1 = self.tri[(c1 / 3) as usize][(c1 % 3) as usize];
        let f2 = self.tri[(c2 / 3) as usize][(c2 % 3) as usize];
        (f1 != f2).then_some((c1, c2))
    }

    fn apply(&mut self, chosen: &[Candidate]) -> usize {
        let mut touched = vec![0u8; self.tri.len()];
        let mut applied = 0usize;
        for cd in chosen {
            let t1 = cd.t1 as usize;
            let t2 = cd.t2 as usize;
            if touched[t1] != 0 || touched[t2] != 0 {
                continue;
            }
            let k1 = cd.k1 as usize;
            let k2 = cd.k2 as usize;
            let a = self.tri[t1][k1];
            let c = self.tri[t1][(k1 + 1) % 3];
            let b = self.tri[t1][(k1 + 2) % 3];
            let d = self.tri[t2][(k2 + 2) % 3];
            self.tri[t1] = [a, d, b];
            self.tri[t2] = [d, c, b];
            touched[t1] = 1;
            touched[t2] = 1;
            applied += 1;
        }
        applied
    }
}

fn sort_candidates(cands: &mut [(Candidate, bool)]) -> Vec<Candidate> {
    let mut chosen: Vec<Candidate> = cands
        .iter()
        .filter(|(_, valid)| *valid)
        .map(|(cand, _)| *cand)
        .collect();
    chosen.sort_by(|x, y| {
        if x.gain != y.gain {
            y.gain.partial_cmp(&x.gain).unwrap()
        } else if x.t1 != y.t1 {
            x.t1.cmp(&y.t1)
        } else {
            x.t2.cmp(&y.t2)
        }
    });
    chosen
}

pub fn flip_edges_to_height(
    geometry: &TriSoup,
    face_parent_id: &[i32],
    sample: impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    settings: &FlipSettings,
    locked: &[u8],
) -> FlipResult {
    let mut result = FlipResult {
        geometry: geometry.clone(),
        face_parent_id: face_parent_id.to_vec(),
        flipped: 0,
    };
    let count = geometry.pos.len();
    let tri_ct = count / 3;
    if count == 0 || settings.passes <= 0 {
        return result;
    }
    let mut weld = QuantizedPointMap::new(WELD_GRID_GEOMETRY, count.min(1 << 22));
    let mut vid = vec![0i32; count];
    let mut pos: Vec<Vec3f> = Vec::new();
    let mut weight: Vec<f32> = Vec::new();
    let has_weight = !geometry.exclude_weight.is_empty();
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id, inserted) = weld.get_or_insert(p, pos.len() as i32);
        if inserted {
            pos.push(p);
            weight.push(if has_weight {
                geometry.exclude_weight[i]
            } else {
                0.0
            });
        } else if has_weight && id >= 0 {
            let slot = &mut weight[id as usize];
            if geometry.exclude_weight[i] > *slot {
                *slot = geometry.exclude_weight[i];
            }
        }
        vid[i] = id;
    }
    let nv = pos.len();
    let mut tri: Vec<[i32; 3]> = vec![[0; 3]; tri_ct];
    let mut fixed = vec![0u8; tri_ct];
    for (t, item) in tri.iter_mut().enumerate() {
        *item = [vid[t * 3], vid[t * 3 + 1], vid[t * 3 + 2]];
        if !locked.is_empty() && t < locked.len() && locked[t] != 0 {
            fixed[t] = 1;
        }
        if has_weight && geometry.exclude_weight[t * 3] > 0.99f32 {
            fixed[t] = 1;
        }
    }
    let nrm = vec![[0.0f32; 3]; nv];
    let face_n = vec![[0.0f32; 3]; tri_ct];
    let mut state = FlipState {
        pos,
        tri,
        fixed,
        nrm,
        face_n,
        h: vec![0.0; nv],
        parent: face_parent_id,
        min_gain: 0.0,
        planar: settings.min_planar_cos as f32,
    };
    state.rebuild_normals();
    for (v, h) in state.h.iter_mut().enumerate() {
        *h = sample(state.pos[v], state.nrm[v], state.nrm[v]);
    }
    let h_lo = state.h.iter().copied().fold(f32::MAX, f32::min);
    let h_hi = state.h.iter().copied().fold(f32::MIN, f32::max);
    let range = h_hi - h_lo;
    if range.is_nan() || range <= 0.0 {
        return result;
    }
    state.min_gain = settings.min_gain_fraction as f32 * range;

    for _pass in 0..settings.passes {
        let edges = state.edges();
        let mut cands: Vec<(Candidate, bool)> = edges
            .into_iter()
            .map(|(c1, c2)| {
                let cand = state.candidate(c1, c2, &sample);
                let valid = cand.is_some();
                (
                    cand.unwrap_or(Candidate {
                        t1: 0,
                        t2: 0,
                        k1: 0,
                        k2: 0,
                        gain: 0.0,
                    }),
                    valid,
                )
            })
            .collect();
        let chosen = sort_candidates(&mut cands);
        let applied = state.apply(&chosen);
        result.flipped += applied;
        if applied == 0 {
            break;
        }
        state.rebuild_normals();
    }

    if result.flipped == 0 {
        return result;
    }
    for (t, tri) in state.tri.iter().enumerate() {
        for (k, &v) in tri.iter().enumerate() {
            let i = t * 3 + k;
            result.geometry.pos[i] = state.pos[v as usize];
            if has_weight {
                result.geometry.exclude_weight[i] = weight[v as usize];
            }
        }
        let mut n = cross_f(
            sub_f(result.geometry.pos[t * 3 + 1], result.geometry.pos[t * 3]),
            sub_f(result.geometry.pos[t * 3 + 2], result.geometry.pos[t * 3]),
        );
        let len = norm_f(n);
        n = if len > 0.0 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        result.geometry.nrm[t * 3] = n;
        result.geometry.nrm[t * 3 + 1] = n;
        result.geometry.nrm[t * 3 + 2] = n;
    }
    result
}
