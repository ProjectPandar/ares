//! `TextureBakeDisplace.cpp:20-292`: smooth-normal displacement along the sampled height.

use std::collections::HashMap;

use super::index::{TriSoup, WELD_GRID_GEOMETRY};
use super::math::{
    Vec3f, add_assign_d, add_d, cast_d, cast_f, cross_d, cross_f, norm_d, norm_f, normalize_d,
    normalize_f, scale_d, sub_d, sub_f,
};

#[derive(Clone, Debug, PartialEq)]
pub struct DisplaceSettings {
    pub amplitude: f32,
    pub symmetric: bool,
    pub bottom_angle_limit: f32,
    pub top_angle_limit: f32,
    pub no_downward_z: bool,
    pub boundary_falloff: f32,
    pub blend_normal_smoothing: i32,
}

impl Default for DisplaceSettings {
    fn default() -> Self {
        Self {
            amplitude: 0.4,
            symmetric: false,
            bottom_angle_limit: 5.0,
            top_angle_limit: 0.0,
            no_downward_z: false,
            boundary_falloff: 0.0,
            blend_normal_smoothing: 32,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplaceBounds {
    pub min: Vec3f,
    pub max: Vec3f,
}

#[inline]
fn norm_v3f(v: Vec3f) -> f32 {
    norm_f(v)
}

/// `apply_displacement` (`TextureBakeDisplace.cpp:20-292`).
#[expect(
    clippy::excessive_nesting,
    reason = "port of the nested falloff grid and Jacobi loops in TextureBakeDisplace.cpp"
)]
pub fn apply_displacement(
    geometry: &TriSoup,
    sample: impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    settings: &DisplaceSettings,
    bounds: &DisplaceBounds,
) -> TriSoup {
    let count = geometry.pos.len();
    if count == 0 {
        return geometry.clone();
    }
    let mut out = TriSoup {
        pos: vec![[0.0; 3]; count],
        nrm: vec![[0.0; 3]; count],
        exclude_weight: Vec::new(),
    };
    let need_id_positions = settings.boundary_falloff > 0.0;
    let mut dedup: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut vertex_id = Vec::with_capacity(count);
    let mut id_pos: Vec<Vec3f> = Vec::new();
    let mut next_id = 0i32;
    for p in &geometry.pos {
        let key = (
            (f64::from(p[0]) * WELD_GRID_GEOMETRY + 0.5).floor() as i64,
            (f64::from(p[1]) * WELD_GRID_GEOMETRY + 0.5).floor() as i64,
            (f64::from(p[2]) * WELD_GRID_GEOMETRY + 0.5).floor() as i64,
        );
        let id = *dedup.entry(key).or_insert_with(|| {
            let id = next_id;
            next_id += 1;
            if need_id_positions {
                id_pos.push(*p);
            }
            id
        });
        vertex_id.push(id);
    }
    let unique_count = next_id as usize;
    let mut smooth_nrm = vec![[0.0f64; 3]; unique_count];
    let mut masked_area = vec![0.0f64; unique_count];
    let mut total_area = vec![0.0f64; unique_count];
    let have_weights = !geometry.exclude_weight.is_empty();
    let mut user_excluded_face = vec![0u8; if have_weights { count / 3 } else { 0 }];
    let mut excluded_pos = vec![0u8; if have_weights { unique_count } else { 0 }];
    for t in (0..count.saturating_sub(2)).step_by(3) {
        let a = cast_d(geometry.pos[t]);
        let face_n = cross_d(
            sub_d(cast_d(geometry.pos[t + 1]), a),
            sub_d(cast_d(geometry.pos[t + 2]), a),
        );
        let face_area = norm_d(face_n);
        let nz = if face_area > 1e-12 {
            face_n[2] / face_area
        } else {
            0.0
        };
        let face_angle = nz.abs().min(1.0).acos() * (180.0 / std::f64::consts::PI);
        let angle_masked = if nz < 0.0 {
            settings.bottom_angle_limit > 0.0
                && face_angle <= f64::from(settings.bottom_angle_limit)
        } else {
            settings.top_angle_limit > 0.0 && face_angle <= f64::from(settings.top_angle_limit)
        };
        let mut user_excluded = false;
        if have_weights {
            let avg = (geometry.exclude_weight[t]
                + geometry.exclude_weight[t + 1]
                + geometry.exclude_weight[t + 2])
                / 3.0f32;
            user_excluded = avg > 0.99f32;
            if user_excluded {
                user_excluded_face[t / 3] = 1;
            }
        }
        for v in 0..3 {
            let vid = vertex_id[t + v] as usize;
            if user_excluded && have_weights {
                excluded_pos[vid] = 1;
            }
            let contribution = scale_d(cast_d(geometry.nrm[t + v]), face_area);
            add_assign_d(&mut smooth_nrm[vid], contribution);
            if angle_masked {
                masked_area[vid] += face_area;
            }
            total_area[vid] += face_area;
        }
    }
    let mut _reliability = vec![0.0f64; unique_count];
    for id in 0..unique_count {
        let len = norm_d(smooth_nrm[id]);
        _reliability[id] = if len > 0.0 && total_area[id] > 0.0 {
            len / total_area[id]
        } else {
            0.0
        };
        smooth_nrm[id] = if len > 0.0 {
            normalize_d(smooth_nrm[id])
        } else {
            [0.0, 0.0, 1.0]
        };
    }
    let mut blend_nrm = smooth_nrm.clone();
    if settings.blend_normal_smoothing > 0 && unique_count > 0 {
        let mut degree = vec![0u32; unique_count];
        let add_degree = |a: i32, b: i32, degree: &mut Vec<u32>| {
            if a != b {
                degree[a as usize] += 1;
                degree[b as usize] += 1;
            }
        };
        for t in (0..count.saturating_sub(2)).step_by(3) {
            let a = vertex_id[t];
            let b = vertex_id[t + 1];
            let c = vertex_id[t + 2];
            add_degree(a, b, &mut degree);
            add_degree(b, c, &mut degree);
            add_degree(c, a, &mut degree);
        }
        let mut csr_start = vec![0u32; unique_count + 1];
        for id in 0..unique_count {
            csr_start[id + 1] = csr_start[id] + degree[id];
        }
        let mut neighbors = vec![0u32; csr_start[unique_count] as usize];
        let mut cursor = vec![0u32; unique_count];
        let add_edge = |a: i32, b: i32, neighbors: &mut Vec<u32>, cursor: &mut Vec<u32>| {
            if a == b {
                return;
            }
            neighbors[csr_start[a as usize] as usize + cursor[a as usize] as usize] = b as u32;
            cursor[a as usize] += 1;
            neighbors[csr_start[b as usize] as usize + cursor[b as usize] as usize] = a as u32;
            cursor[b as usize] += 1;
        };
        for t in (0..count.saturating_sub(2)).step_by(3) {
            let a = vertex_id[t];
            let b = vertex_id[t + 1];
            let c = vertex_id[t + 2];
            add_edge(a, b, &mut neighbors, &mut cursor);
            add_edge(b, c, &mut neighbors, &mut cursor);
            add_edge(c, a, &mut neighbors, &mut cursor);
        }
        let mut cur = smooth_nrm.clone();
        let mut nxt = vec![[0.0f64; 3]; unique_count];
        for _ in 0..settings.blend_normal_smoothing {
            for id in 0..unique_count {
                let s = csr_start[id];
                let e = csr_start[id + 1];
                if e == s {
                    nxt[id] = cur[id];
                    continue;
                }
                let mut sum = [0.0f64; 3];
                for k in s..e {
                    let neighbor = cur[neighbors[k as usize] as usize];
                    sum[0] += neighbor[0];
                    sum[1] += neighbor[1];
                    sum[2] += neighbor[2];
                }
                let denom = f64::from(e - s);
                sum = [sum[0] / denom, sum[1] / denom, sum[2] / denom];
                let len = norm_d(sum);
                nxt[id] = if len > 1e-12 {
                    normalize_d(sum)
                } else {
                    cur[id]
                };
            }
            std::mem::swap(&mut cur, &mut nxt);
        }
        blend_nrm = cur;
    }
    let mut falloff: Vec<f64> = Vec::new();
    if settings.boundary_falloff > 0.0 && unique_count > 0 {
        let mut boundary: Vec<Vec3f> = Vec::new();
        for id in 0..unique_count {
            let frac = if total_area[id] > 0.0 {
                masked_area[id] / total_area[id]
            } else {
                0.0
            };
            let on_excl = !excluded_pos.is_empty() && excluded_pos[id] != 0;
            if on_excl || (frac > 0.0 && frac < 1.0) {
                boundary.push(id_pos[id]);
            }
        }
        falloff = vec![1.0; unique_count];
        if !boundary.is_empty() {
            let mut lo = boundary[0];
            let mut hi = boundary[0];
            for p in &boundary {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            let mut span = [0.0f32; 3];
            for k in 0..3 {
                span[k] = (hi[k] - lo[k]).max(1e-6f32);
            }
            let res = ((boundary.len() as f64).cbrt() * 2.0)
                .ceil()
                .clamp(4.0, 128.0) as i32;
            let cell = [
                span[0] / res as f32,
                span[1] / res as f32,
                span[2] / res as f32,
            ];
            let cell_min = cell[0].min(cell[1]).min(cell[2]);
            let cell_of = |p: Vec3f| -> [i32; 3] {
                let mut c = [0i32; 3];
                for k in 0..3 {
                    c[k] = ((p[k] - lo[k]) / span[k] * (res as f32)) as i32;
                    c[k] = c[k].clamp(0, res - 1);
                }
                c
            };
            let cell_index = |x: i32, y: i32, z: i32| -> usize {
                z as usize * res as usize * res as usize + y as usize * res as usize + x as usize
            };
            let mut grid: Vec<Vec<i32>> = vec![Vec::new(); (res * res * res) as usize];
            for (i, p) in boundary.iter().enumerate() {
                let c = cell_of(*p);
                grid[cell_index(c[0], c[1], c[2])].push(i as i32);
            }
            let radius = f64::from(settings.boundary_falloff);
            for id in 0..unique_count {
                let p = id_pos[id];
                let c = cell_of(p);
                let mut best = f64::MAX;
                for r in 0..res {
                    for dz in -r..=r {
                        for dy in -r..=r {
                            for dx in -r..=r {
                                if r > 0 && dx.abs() != r && dy.abs() != r && dz.abs() != r {
                                    continue;
                                }
                                let qx = c[0] + dx;
                                let qy = c[1] + dy;
                                let qz = c[2] + dz;
                                if qx < 0 || qy < 0 || qz < 0 || qx >= res || qy >= res || qz >= res
                                {
                                    continue;
                                }
                                for bi in &grid[cell_index(qx, qy, qz)] {
                                    let diff = sub_f(boundary[*bi as usize], p);
                                    let d = f64::from(norm_v3f(diff));
                                    if d < best {
                                        best = d;
                                    }
                                }
                            }
                        }
                    }
                    if best <= f64::from(r) * f64::from(cell_min) {
                        break;
                    }
                }
                falloff[id] = if best == f64::MAX || radius <= 0.0 {
                    1.0
                } else {
                    (best / radius).clamp(0.0, 1.0)
                };
            }
        }
    }
    let mut grey = vec![0.0f64; unique_count];
    let mut representative = vec![-1i32; unique_count];
    for (i, &vid) in vertex_id.iter().enumerate() {
        if representative[vid as usize] < 0 {
            representative[vid as usize] = i as i32;
        }
    }
    for vid in 0..unique_count {
        let rep = representative[vid];
        if rep < 0 {
            continue;
        }
        grey[vid] = f64::from(sample(
            geometry.pos[rep as usize],
            cast_f(smooth_nrm[vid]),
            cast_f(blend_nrm[vid]),
        ));
    }
    for i in 0..count {
        let p = geometry.pos[i];
        let vid = vertex_id[i] as usize;
        let face_excluded = !user_excluded_face.is_empty() && user_excluded_face[i / 3] != 0;
        let sealed_boundary = !face_excluded && !excluded_pos.is_empty() && excluded_pos[vid] != 0;
        let masked_frac = if total_area[vid] > 0.0 {
            masked_area[vid] / total_area[vid]
        } else {
            0.0
        };
        let centered = if settings.symmetric {
            grey[vid] - 0.5
        } else {
            grey[vid]
        };
        let ramp = if falloff.is_empty() {
            1.0
        } else {
            falloff[vid]
        };
        let disp = if face_excluded || sealed_boundary {
            0.0
        } else {
            ramp * (1.0 - masked_frac) * centered * f64::from(settings.amplitude)
        };
        let mut moved = add_d(cast_d(p), scale_d(smooth_nrm[vid], disp));
        if masked_frac > 0.0 {
            if settings.bottom_angle_limit > 0.0 && moved[2] < f64::from(p[2]) {
                moved[2] = f64::from(p[2]);
            }
            if settings.top_angle_limit > 0.0 && moved[2] > f64::from(p[2]) {
                moved[2] = f64::from(p[2]);
            }
        }
        if settings.no_downward_z && moved[2] < f64::from(p[2]) {
            moved[2] = f64::from(p[2]);
        }
        if settings.no_downward_z && f64::from(p[2]) <= f64::from(bounds.min[2]) + 1e-5 {
            moved[2] = f64::from(p[2]);
        }
        out.pos[i] = cast_f(moved);
    }
    for f in 0..count / 3 {
        let t = f * 3;
        let n = normalize_f(cross_f(
            sub_f(out.pos[t + 1], out.pos[t]),
            sub_f(out.pos[t + 2], out.pos[t]),
        ));
        out.nrm[t] = n;
        out.nrm[t + 1] = n;
        out.nrm[t + 2] = n;
    }
    out.exclude_weight = geometry.exclude_weight.clone();
    out
}
