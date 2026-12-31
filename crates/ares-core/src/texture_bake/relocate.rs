//! `TextureBakeRelocate.cpp`: tangential Newton relocation onto height-map contours
//! (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::math::{
    Vec3f, add_f, cross_f, dot_f, norm_f, normalize_f, scale_f, squared_norm_f, sub_f,
};

#[derive(Clone, Debug)]
pub struct RelocateSettings {
    pub iterations: i32,
    pub max_move_fraction: f64,
    pub min_gradient_fraction: f64,
    pub contour_level: f64,
    pub gradient_step_fraction: f64,
}

impl Default for RelocateSettings {
    fn default() -> Self {
        Self {
            iterations: 3,
            max_move_fraction: 0.35,
            min_gradient_fraction: 0.05,
            contour_level: 0.5,
            gradient_step_fraction: 0.25,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RelocateResult {
    pub geometry: TriSoup,
    pub moved: usize,
    pub rejected: usize,
}

fn tangent_basis(n: Vec3f) -> (Vec3f, Vec3f) {
    let a = if n[0].abs() < 0.9f32 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let t1 = normalize_f(cross_f(n, a));
    let t2 = normalize_f(cross_f(n, t1));
    (t1, t2)
}

fn rebuild_frames(vid: &[i32], pos: &[Vec3f], nrm: &mut [Vec3f], edge_len: &mut [f32]) {
    let nv = pos.len();
    for n in nrm.iter_mut() {
        *n = [0.0; 3];
    }
    for e in edge_len.iter_mut() {
        *e = 0.0;
    }
    let mut deg = vec![0u32; nv];
    for t in 0..vid.len() / 3 {
        let a = vid[t * 3] as usize;
        let b = vid[t * 3 + 1] as usize;
        let c = vid[t * 3 + 2] as usize;
        let fn_v = cross_f(sub_f(pos[b], pos[a]), sub_f(pos[c], pos[a]));
        for k in 0..3 {
            let u = vid[t * 3 + k] as usize;
            let w = vid[t * 3 + (k + 1) % 3] as usize;
            for axis in 0..3 {
                nrm[u][axis] += fn_v[axis];
            }
            edge_len[u] += norm_f(sub_f(pos[w], pos[u]));
            deg[u] += 1;
        }
    }
    for v in 0..nv {
        let l = norm_f(nrm[v]);
        nrm[v] = if l > 0.0 {
            [nrm[v][0] / l, nrm[v][1] / l, nrm[v][2] / l]
        } else {
            [0.0, 0.0, 1.0]
        };
        edge_len[v] = if deg[v] > 0 {
            edge_len[v] / deg[v] as f32
        } else {
            0.0
        };
    }
}

fn freeze_locked(vid: &[i32], tri_ct: usize, locked: &[u8], frozen: &mut [u8]) {
    for (t, &flag) in locked.iter().take(tri_ct).enumerate() {
        if flag != 0 {
            for &v in &vid[t * 3..t * 3 + 3] {
                frozen[v as usize] = 1;
            }
        }
    }
}

struct MoveCheck<'a> {
    pos: &'a [Vec3f],
    vid: &'a [i32],
    inc: &'a [u32],
    start: &'a [u32],
    nrm: &'a [Vec3f],
}

impl MoveCheck<'_> {
    fn valid(&self, v: usize) -> bool {
        let mut k = self.start[v];
        while k < self.start[v + 1] {
            let t = (self.inc[k as usize] as usize) / 3;
            let a = self.pos[self.vid[t * 3] as usize];
            let n2 = cross_f(
                sub_f(self.pos[self.vid[t * 3 + 1] as usize], a),
                sub_f(self.pos[self.vid[t * 3 + 2] as usize], a),
            );
            if squared_norm_f(n2) <= 0.0 || dot_f(normalize_f(n2), self.nrm[v]) < 0.0 {
                return false;
            }
            k += 1;
        }
        true
    }
}

pub fn relocate_to_contours(
    geometry: &TriSoup,
    sample: impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    settings: &RelocateSettings,
    locked: &[u8],
) -> RelocateResult {
    let mut result = RelocateResult {
        geometry: geometry.clone(),
        moved: 0,
        rejected: 0,
    };
    let count = geometry.pos.len();
    let tri_ct = count / 3;
    if count == 0 || settings.iterations <= 0 {
        return result;
    }
    let mut weld = QuantizedPointMap::new(WELD_GRID_GEOMETRY, count.min(1 << 22));
    let mut vid = vec![0i32; count];
    let mut pos: Vec<Vec3f> = Vec::new();
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id, inserted) = weld.get_or_insert(p, pos.len() as i32);
        if inserted {
            pos.push(p);
        }
        vid[i] = id;
    }
    let nv = pos.len();

    let mut start = vec![0u32; nv + 1];
    for &id in &vid {
        start[id as usize + 1] += 1;
    }
    for v in 0..nv {
        start[v + 1] += start[v];
    }
    let mut inc = vec![0u32; count];
    let mut cursor = vec![0u32; nv];
    for (i, &id) in vid.iter().enumerate() {
        let v = id as usize;
        inc[(start[v] + cursor[v]) as usize] = i as u32;
        cursor[v] += 1;
    }

    let mut frozen = vec![0u8; nv];
    if !locked.is_empty() {
        freeze_locked(&vid, tri_ct, locked, &mut frozen);
    }

    let mut edge_len = vec![0f32; nv];
    let mut nrm = vec![[0.0f32; 3]; nv];
    rebuild_frames(&vid, &pos, &mut nrm, &mut edge_len);

    let mut h_lo = f64::MAX;
    let mut h_hi = -h_lo;
    {
        let mut h0 = vec![0f32; nv];
        for v in 0..nv {
            h0[v] = sample(pos[v], nrm[v], nrm[v]);
        }
        for &h in &h0 {
            h_lo = h_lo.min(f64::from(h));
            h_hi = h_hi.max(f64::from(h));
        }
    }
    let h_range = h_hi - h_lo;
    if h_range.is_nan() || h_range <= 0.0 {
        return result;
    }
    let target = h_lo + h_range * settings.contour_level;
    let min_grad = h_range * settings.min_gradient_fraction;
    let mut ever_moved = vec![0u8; nv];

    for _iter in 0..settings.iterations {
        let mut proposal = vec![[0.0f32; 3]; nv];
        let mut want = vec![0u8; nv];
        for v in 0..nv {
            if frozen[v] != 0 || edge_len[v] <= 0.0 {
                continue;
            }
            let n = nrm[v];
            let (t1, t2) = tangent_basis(n);
            let eps = edge_len[v] * settings.gradient_step_fraction as f32;
            if eps <= 0.0 {
                continue;
            }
            let h = f64::from(sample(pos[v], n, n));
            let plus1 = add_f(pos[v], scale_f(t1, eps));
            let minus1 = sub_f(pos[v], scale_f(t1, eps));
            let plus2 = add_f(pos[v], scale_f(t2, eps));
            let minus2 = sub_f(pos[v], scale_f(t2, eps));
            let gx = (f64::from(sample(plus1, n, n)) - f64::from(sample(minus1, n, n)))
                / (2.0 * f64::from(eps));
            let gy = (f64::from(sample(plus2, n, n)) - f64::from(sample(minus2, n, n)))
                / (2.0 * f64::from(eps));
            let g2 = gx * gx + gy * gy;
            if g2 <= 0.0 {
                continue;
            }
            if g2.sqrt() * f64::from(edge_len[v]) < min_grad {
                continue;
            }
            let s = -(h - target) / g2;
            let mut d = add_f(scale_f(t1, (s * gx) as f32), scale_f(t2, (s * gy) as f32));
            let cap = edge_len[v] * settings.max_move_fraction as f32;
            let len = norm_f(d);
            if len <= 0.0 {
                continue;
            }
            if len > cap {
                let factor = cap / len;
                d = scale_f(d, factor);
            }
            proposal[v] = add_f(pos[v], d);
            want[v] = 1;
        }

        let mut applied = 0usize;
        for v in 0..nv {
            if want[v] == 0 {
                continue;
            }
            let old = pos[v];
            pos[v] = proposal[v];
            let check = MoveCheck {
                pos: &pos,
                vid: &vid,
                inc: &inc,
                start: &start,
                nrm: &nrm,
            };
            let ok = check.valid(v);
            if ok {
                applied += 1;
                ever_moved[v] = 1;
            } else {
                pos[v] = old;
                result.rejected += 1;
            }
        }
        if applied == 0 {
            break;
        }
        rebuild_frames(&vid, &pos, &mut nrm, &mut edge_len);
    }

    for &m in &ever_moved {
        result.moved += usize::from(m != 0);
    }
    for (i, &id) in vid.iter().enumerate() {
        result.geometry.pos[i] = pos[id as usize];
    }
    for t in 0..tri_ct {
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
