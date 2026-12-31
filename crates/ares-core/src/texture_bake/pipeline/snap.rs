//! Bottom clamp and bed snap (`TextureBakePipeline.cpp:25-115`).

use super::super::index::{QuantizedPointMap, TriSoup, WELD_GRID_DECIMATION};
use super::super::math::{Vec3f, cast_d, cross_f, dot_d, norm_f, squared_norm_d, sub_f};

pub fn clamp_below_bottom(geometry: &mut TriSoup, bottom_z: f32) {
    let count = geometry.pos.len();
    let mut t = 0usize;
    while t + 2 < count {
        let dirty = geometry.pos[t..t + 3].iter().any(|p| p[2] < bottom_z);
        if dirty {
            for p in &mut geometry.pos[t..t + 3] {
                p[2] = p[2].max(bottom_z);
            }
            let n =
                normalize_face_normal(geometry.pos[t + 1], geometry.pos[t], geometry.pos[t + 2]);
            geometry.nrm[t..t + 3].fill(n);
        }
        t += 3;
    }
}

fn normalize_face_normal(b: Vec3f, a: Vec3f, c: Vec3f) -> Vec3f {
    let mut n = cross_f(sub_f(b, a), sub_f(c, a));
    let len = norm_f(n);
    if len > 0.0 {
        n = [n[0] / len, n[1] / len, n[2] / len];
    } else {
        n = [0.0, 0.0, 1.0];
    }
    n
}

pub fn snap_bottom_to_flat(geometry: &mut TriSoup, bottom_z: f32, tol: f64) -> usize {
    let vert_count = geometry.pos.len();
    let tri_count = vert_count / 3;
    if tri_count == 0 || tol <= 0.0 {
        return 0;
    }
    let mut weld = QuantizedPointMap::new(WELD_GRID_DECIMATION, vert_count.min(1 << 22));
    let mut vid = vec![0i32; vert_count];
    let mut unique = 0i32;
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id, inserted) = weld.get_or_insert(p, unique);
        vid[i] = id;
        if inserted {
            unique += 1;
        }
    }
    let mut start = vec![0u32; unique as usize + 1];
    for &id in &vid {
        start[id as usize + 1] += 1;
    }
    for id in 0..unique as usize {
        start[id + 1] += start[id];
    }
    let mut inc = vec![0u32; vert_count];
    let mut cursor = vec![0u32; unique as usize];
    for (i, &id) in vid.iter().enumerate() {
        let slot = (start[id as usize] + cursor[id as usize]) as usize;
        inc[slot] = i as u32;
        cursor[id as usize] += 1;
    }
    let fold_cos = (75.0 * std::f64::consts::PI / 180.0).cos();
    let mut dirty_tri = vec![0u8; tri_count];
    for id in 0..unique as usize {
        let first = inc[start[id] as usize] as usize;
        let z = geometry.pos[first][2];
        if z == bottom_z || (f64::from(z) - f64::from(bottom_z)).abs() > tol {
            continue;
        }
        let check = SnapCheck {
            geometry,
            vid: &vid,
            inc: &inc,
            start: &start,
            id: id as i32,
            bottom_z,
            fold_cos,
        };
        if !check.keeps_faces() {
            continue;
        }
        for &slot in &inc[start[id] as usize..start[id + 1] as usize] {
            let idx = slot as usize;
            geometry.pos[idx][2] = bottom_z;
            dirty_tri[idx / 3] = 1;
        }
    }
    let mut dirty = 0usize;
    for (t, &flag) in dirty_tri.iter().enumerate() {
        if flag == 0 {
            continue;
        }
        dirty += 1;
        let n = normalize_face_normal(
            geometry.pos[t * 3 + 1],
            geometry.pos[t * 3],
            geometry.pos[t * 3 + 2],
        );
        geometry.nrm[t * 3..t * 3 + 3].fill(n);
    }
    dirty
}

struct SnapCheck<'a> {
    geometry: &'a TriSoup,
    vid: &'a [i32],
    inc: &'a [u32],
    start: &'a [u32],
    id: i32,
    bottom_z: f32,
    fold_cos: f64,
}

impl SnapCheck<'_> {
    fn keeps_faces(&self) -> bool {
        let range =
            self.start[self.id as usize] as usize..self.start[self.id as usize + 1] as usize;
        for &slot in &self.inc[range] {
            if !self.face_kept(slot as usize / 3) {
                return false;
            }
        }
        true
    }

    fn face_kept(&self, t: usize) -> bool {
        let mut p = [
            self.geometry.pos[t * 3],
            self.geometry.pos[t * 3 + 1],
            self.geometry.pos[t * 3 + 2],
        ];
        for (v, point) in p.iter_mut().enumerate() {
            point[2] = if self.vid[t * 3 + v] == self.id {
                self.bottom_z
            } else {
                point[2]
            };
        }
        let on = cast_d(cross_f(
            sub_f(self.geometry.pos[t * 3 + 1], self.geometry.pos[t * 3]),
            sub_f(self.geometry.pos[t * 3 + 2], self.geometry.pos[t * 3]),
        ));
        let nn = cast_d(cross_f(sub_f(p[1], p[0]), sub_f(p[2], p[0])));
        let o2 = squared_norm_d(on);
        let n2 = squared_norm_d(nn);
        if n2 < 1e-20 {
            return false;
        }
        if o2 < 1e-20 {
            return true;
        }
        let dot = dot_d(on, nn);
        dot >= 0.0 && dot * dot >= self.fold_cos * self.fold_cos * o2 * n2
    }
}
