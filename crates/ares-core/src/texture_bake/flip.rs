//! `TextureBakeFlip.cpp`: data-dependent edge flipping (`3c88cf76` v2.5.5).

use std::collections::HashMap;

use super::index::{TriSoup, WELD_GRID_GEOMETRY};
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

#[derive(Clone, Copy)]
struct Candidate {
    t1: u32,
    t2: u32,
    k1: u8,
    k2: u8,
    gain: f32,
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
    let mut weld: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut vid = vec![0i32; count];
    let mut pos: Vec<Vec3f> = Vec::new();
    let mut weight: Vec<f32> = Vec::new();
    let has_weight = !geometry.exclude_weight.is_empty();
    for i in 0..count {
        let key = point_key(geometry.pos[i], WELD_GRID_GEOMETRY);
        let inserted = !weld.contains_key(&key);
        let id = *weld.entry(key).or_insert(pos.len() as i32);
        if inserted {
            pos.push(geometry.pos[i]);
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
    for t in 0..tri_ct {
        tri[t] = [vid[t * 3], vid[t * 3 + 1], vid[t * 3 + 2]];
        if !locked.is_empty() && t < locked.len() && locked[t] != 0 {
            fixed[t] = 1;
        }
        if has_weight && geometry.exclude_weight[t * 3] > 0.99f32 {
            fixed[t] = 1;
        }
    }
    let mut nrm = vec![[0.0f32; 3]; nv];
    let mut face_n = vec![[0.0f32; 3]; tri_ct];
    let rebuild_normals =
        |pos: &[Vec3f], tri: &[[i32; 3]], nrm: &mut [Vec3f], face_n: &mut [Vec3f]| {
            for n in nrm.iter_mut() {
                *n = [0.0; 3];
            }
            for t in 0..tri.len() {
                let fn_v = cross_f(
                    sub_f(pos[tri[t][1] as usize], pos[tri[t][0] as usize]),
                    sub_f(pos[tri[t][2] as usize], pos[tri[t][0] as usize]),
                );
                face_n[t] = fn_v;
                for k in 0..3 {
                    let u = tri[t][k] as usize;
                    for axis in 0..3 {
                        nrm[u][axis] += fn_v[axis];
                    }
                }
            }
            for n in nrm.iter_mut() {
                let l = norm_f(*n);
                *n = if l > 0.0 {
                    [n[0] / l, n[1] / l, n[2] / l]
                } else {
                    [0.0, 0.0, 1.0]
                };
            }
        };
    rebuild_normals(&pos, &tri, &mut nrm, &mut face_n);
    let mut h = vec![0f32; nv];
    for v in 0..nv {
        h[v] = sample(pos[v], nrm[v], nrm[v]);
    }
    let mut h_lo = f32::MAX;
    let mut h_hi = -h_lo;
    for &x in &h {
        h_lo = h_lo.min(x);
        h_hi = h_hi.max(x);
    }
    let range = h_hi - h_lo;
    if range.is_nan() || range <= 0.0 {
        return result;
    }
    let min_gain = settings.min_gain_fraction as f32 * range;
    let planar = settings.min_planar_cos as f32;

    for _pass in 0..settings.passes {
        struct Half {
            key: u64,
            corner: u32,
        }
        let mut half: Vec<Half> = Vec::with_capacity(count);
        for t in 0..tri_ct {
            for k in 0..3 {
                let from = tri[t][k];
                let to = tri[t][(k + 1) % 3];
                if from == to {
                    continue;
                }
                let lo = from.min(to) as u32;
                let hi = from.max(to) as u32;
                half.push(Half {
                    key: (u64::from(lo) << 32) | u64::from(hi),
                    corner: (t * 3 + k) as u32,
                });
            }
        }
        half.sort_by(|x, y| {
            if x.key != y.key {
                x.key.cmp(&y.key)
            } else {
                x.corner.cmp(&y.corner)
            }
        });
        let mut edges: Vec<(u32, u32)> = Vec::with_capacity(half.len() / 2);
        let mut i = 0usize;
        while i < half.len() {
            let mut j = i + 1;
            while j < half.len() && half[j].key == half[i].key {
                j += 1;
            }
            if j - i == 2 {
                let c1 = half[i].corner;
                let c2 = half[i + 1].corner;
                let f1 = tri[(c1 / 3) as usize][(c1 % 3) as usize];
                let f2 = tri[(c2 / 3) as usize][(c2 % 3) as usize];
                if f1 != f2 {
                    edges.push((c1, c2));
                }
            }
            i = j;
        }
        let mut cands = vec![
            Candidate {
                t1: 0,
                t2: 0,
                k1: 0,
                k2: 0,
                gain: 0.0
            };
            edges.len()
        ];
        let mut valid = vec![0u8; edges.len()];
        for i in 0..edges.len() {
            let c1 = edges[i].0;
            let c2 = edges[i].1;
            let t1 = (c1 / 3) as usize;
            let t2 = (c2 / 3) as usize;
            let k1 = (c1 % 3) as usize;
            let k2 = (c2 % 3) as usize;
            if fixed[t1] != 0 || fixed[t2] != 0 {
                continue;
            }
            if !face_parent_id.is_empty() && face_parent_id[t1] != face_parent_id[t2] {
                continue;
            }
            let a = tri[t1][k1];
            let c = tri[t1][(k1 + 1) % 3];
            let b = tri[t1][(k1 + 2) % 3];
            let d = tri[t2][(k2 + 2) % 3];
            if b == d {
                continue;
            }
            let hmin = h[a as usize]
                .min(h[b as usize])
                .min(h[c as usize])
                .min(h[d as usize]);
            let hmax = h[a as usize]
                .max(h[b as usize])
                .max(h[c as usize])
                .max(h[d as usize]);
            if hmax - hmin < min_gain {
                continue;
            }
            let n1 = face_n[t1];
            let n2 = face_n[t2];
            let l1 = norm_f(n1);
            let l2 = norm_f(n2);
            if l1 <= 0.0 || l2 <= 0.0 || dot_f(n1, n2) < planar * l1 * l2 {
                continue;
            }
            let quad_n = normalize_f(add_f(n1, n2));
            let pa = pos[a as usize];
            let pb = pos[b as usize];
            let pc = pos[c as usize];
            let pd = pos[d as usize];
            let m1 = cross_f(sub_f(pd, pa), sub_f(pb, pa));
            let m2 = cross_f(sub_f(pc, pd), sub_f(pb, pd));
            let area_old = l1 + l2;
            let area_new = dot_f(m1, quad_n) + dot_f(m2, quad_n);
            let min_part = 0.05f32 * area_old;
            if dot_f(m1, quad_n) < min_part || dot_f(m2, quad_n) < min_part {
                continue;
            }
            if (area_new - area_old).abs() > 0.02f32 * area_old {
                continue;
            }
            let mid_err = |u: i32, w: i32| -> f32 {
                let p = scale_f(add_f(pos[u as usize], pos[w as usize]), 0.5f32);
                let mut n = add_f(nrm[u as usize], nrm[w as usize]);
                let l = norm_f(n);
                n = if l > 0.0 {
                    [n[0] / l, n[1] / l, n[2] / l]
                } else {
                    quad_n
                };
                (sample(p, n, n) - 0.5f32 * (h[u as usize] + h[w as usize])).abs()
            };
            let gain = mid_err(a, c) - mid_err(b, d);
            if gain < min_gain {
                continue;
            }
            cands[i] = Candidate {
                t1: t1 as u32,
                t2: t2 as u32,
                k1: k1 as u8,
                k2: k2 as u8,
                gain,
            };
            valid[i] = 1;
        }
        let mut chosen: Vec<Candidate> = Vec::new();
        for i in 0..cands.len() {
            if valid[i] != 0 {
                chosen.push(cands[i]);
            }
        }
        chosen.sort_by(|x, y| {
            if x.gain != y.gain {
                y.gain.partial_cmp(&x.gain).unwrap()
            } else if x.t1 != y.t1 {
                x.t1.cmp(&y.t1)
            } else {
                x.t2.cmp(&y.t2)
            }
        });
        let mut touched = vec![0u8; tri_ct];
        let mut applied = 0usize;
        for cd in chosen {
            let t1 = cd.t1 as usize;
            let t2 = cd.t2 as usize;
            if touched[t1] != 0 || touched[t2] != 0 {
                continue;
            }
            let k1 = cd.k1 as usize;
            let k2 = cd.k2 as usize;
            let a = tri[t1][k1];
            let c = tri[t1][(k1 + 1) % 3];
            let b = tri[t1][(k1 + 2) % 3];
            let d = tri[t2][(k2 + 2) % 3];
            tri[t1] = [a, d, b];
            tri[t2] = [d, c, b];
            touched[t1] = 1;
            touched[t2] = 1;
            applied += 1;
        }
        result.flipped += applied;
        if applied == 0 {
            break;
        }
        rebuild_normals(&pos, &tri, &mut nrm, &mut face_n);
    }

    if result.flipped == 0 {
        return result;
    }
    for t in 0..tri_ct {
        for k in 0..3 {
            let i = t * 3 + k;
            let v = tri[t][k] as usize;
            result.geometry.pos[i] = pos[v];
            if has_weight {
                result.geometry.exclude_weight[i] = weight[v];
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
