//! Smooth-normal and blend-normal accumulation (`TextureBakeDisplace.cpp`).

use super::super::index::TriSoup;
use super::super::math::{add_assign_d, cast_d, cross_d, norm_d, normalize_d, scale_d, sub_d};
use super::DisplaceSettings;

pub(super) struct Areas {
    pub(super) smooth_nrm: Vec<[f64; 3]>,
    pub(super) masked_area: Vec<f64>,
    pub(super) total_area: Vec<f64>,
    pub(super) user_excluded_face: Vec<u8>,
    pub(super) excluded_pos: Vec<u8>,
}

fn face_is_masked(face_n: [f64; 3], face_area: f64, settings: &DisplaceSettings) -> bool {
    let nz = if face_area > 1e-12 {
        face_n[2] / face_area
    } else {
        0.0
    };
    let face_angle = nz.abs().min(1.0).acos() * (180.0 / std::f64::consts::PI);
    if nz < 0.0 {
        settings.bottom_angle_limit > 0.0 && face_angle <= f64::from(settings.bottom_angle_limit)
    } else {
        settings.top_angle_limit > 0.0 && face_angle <= f64::from(settings.top_angle_limit)
    }
}

pub(super) fn accumulate_areas(
    geometry: &TriSoup,
    vertex_id: &[i32],
    settings: &DisplaceSettings,
    unique_count: usize,
) -> Areas {
    let count = geometry.pos.len();
    let have_weights = !geometry.exclude_weight.is_empty();
    let mut smooth_nrm = vec![[0.0f64; 3]; unique_count];
    let mut masked_area = vec![0.0f64; unique_count];
    let mut total_area = vec![0.0f64; unique_count];
    let mut user_excluded_face = vec![0u8; if have_weights { count / 3 } else { 0 }];
    let mut excluded_pos = vec![0u8; if have_weights { unique_count } else { 0 }];
    for t in (0..count.saturating_sub(2)).step_by(3) {
        let a = cast_d(geometry.pos[t]);
        let face_n = cross_d(
            sub_d(cast_d(geometry.pos[t + 1]), a),
            sub_d(cast_d(geometry.pos[t + 2]), a),
        );
        let face_area = norm_d(face_n);
        let angle_masked = face_is_masked(face_n, face_area, settings);
        let user_excluded = have_weights && {
            let avg = (geometry.exclude_weight[t]
                + geometry.exclude_weight[t + 1]
                + geometry.exclude_weight[t + 2])
                / 3.0f32;
            avg > 0.99f32
        };
        if user_excluded {
            user_excluded_face[t / 3] = 1;
        }
        for v in 0..3 {
            let vid = vertex_id[t + v] as usize;
            if user_excluded {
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
    for n in &mut smooth_nrm {
        let len = norm_d(*n);
        *n = if len > 0.0 {
            normalize_d(*n)
        } else {
            [0.0, 0.0, 1.0]
        };
    }
    Areas {
        smooth_nrm,
        masked_area,
        total_area,
        user_excluded_face,
        excluded_pos,
    }
}

fn adjacency(vertex_id: &[i32], unique_count: usize) -> (Vec<u32>, Vec<u32>) {
    let count = vertex_id.len();
    let mut degree = vec![0u32; unique_count];
    let add_degree = |a: i32, b: i32, degree: &mut Vec<u32>| {
        if a != b {
            degree[a as usize] += 1;
            degree[b as usize] += 1;
        }
    };
    for t in (0..count.saturating_sub(2)).step_by(3) {
        let (a, b, c) = (vertex_id[t], vertex_id[t + 1], vertex_id[t + 2]);
        add_degree(a, b, &mut degree);
        add_degree(b, c, &mut degree);
        add_degree(c, a, &mut degree);
    }
    let mut start = vec![0u32; unique_count + 1];
    for id in 0..unique_count {
        start[id + 1] = start[id] + degree[id];
    }
    let mut neighbors = vec![0u32; start[unique_count] as usize];
    let mut cursor = vec![0u32; unique_count];
    for t in (0..count.saturating_sub(2)).step_by(3) {
        let (a, b, c) = (vertex_id[t], vertex_id[t + 1], vertex_id[t + 2]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from == to {
                continue;
            }
            neighbors[start[from as usize] as usize + cursor[from as usize] as usize] = to as u32;
            cursor[from as usize] += 1;
            neighbors[start[to as usize] as usize + cursor[to as usize] as usize] = from as u32;
            cursor[to as usize] += 1;
        }
    }
    (start, neighbors)
}

fn smooth_once(start: &[u32], neighbors: &[u32], cur: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut nxt = vec![[0.0f64; 3]; cur.len()];
    for id in 0..cur.len() {
        let (s, e) = (start[id], start[id + 1]);
        if e == s {
            nxt[id] = cur[id];
            continue;
        }
        let mut sum = [0.0f64; 3];
        for &index in &neighbors[s as usize..e as usize] {
            let neighbor = cur[index as usize];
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
    nxt
}

pub(super) fn blend_normals(
    vertex_id: &[i32],
    unique_count: usize,
    smooth_nrm: &[[f64; 3]],
    iterations: i32,
) -> Vec<[f64; 3]> {
    if iterations <= 0 || unique_count == 0 {
        return smooth_nrm.to_vec();
    }
    let (start, neighbors) = adjacency(vertex_id, unique_count);
    let mut cur = smooth_nrm.to_vec();
    for _ in 0..iterations {
        cur = smooth_once(&start, &neighbors, &cur);
    }
    cur
}
