//! `TextureBakeDisplace.cpp:20-292`: smooth-normal displacement along the sampled height.

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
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

struct Areas {
    smooth_nrm: Vec<[f64; 3]>,
    masked_area: Vec<f64>,
    total_area: Vec<f64>,
    user_excluded_face: Vec<u8>,
    excluded_pos: Vec<u8>,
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

fn accumulate_areas(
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

fn blend_normals(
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

struct ShellSpan {
    c: [i32; 3],
    r: i32,
    dy: i32,
    dz: i32,
    p: Vec3f,
}

struct BoundaryGrid<'a> {
    boundary: &'a [Vec3f],
    lo: [f32; 3],
    span: [f32; 3],
    res: i32,
    cells: Vec<Vec<i32>>,
}

impl BoundaryGrid<'_> {
    fn cell_of(&self, p: Vec3f) -> [i32; 3] {
        let mut c = [0i32; 3];
        for (k, slot) in c.iter_mut().enumerate() {
            *slot = ((p[k] - self.lo[k]) / self.span[k] * (self.res as f32)) as i32;
            *slot = (*slot).clamp(0, self.res - 1);
        }
        c
    }

    fn index(&self, x: i32, y: i32, z: i32) -> usize {
        let r = self.res as usize;
        z as usize * r * r + y as usize * r + x as usize
    }

    fn shell_span(&self, span: ShellSpan, best: &mut f64) {
        for dx in -span.r..=span.r {
            if span.r > 0
                && dx.abs() != span.r
                && span.dy.abs() != span.r
                && span.dz.abs() != span.r
            {
                continue;
            }
            let q = [span.c[0] + dx, span.c[1] + span.dy, span.c[2] + span.dz];
            if q.iter().any(|&v| v < 0 || v >= self.res) {
                continue;
            }
            for &bi in &self.cells[self.index(q[0], q[1], q[2])] {
                let d = f64::from(norm_f(sub_f(self.boundary[bi as usize], span.p)));
                *best = (*best).min(d);
            }
        }
    }

    fn shell(&self, c: [i32; 3], r: i32, best: &mut f64, p: Vec3f) {
        for dz in -r..=r {
            for dy in -r..=r {
                let span = ShellSpan { c, r, dy, dz, p };
                self.shell_span(span, best);
            }
        }
    }

    fn nearest(&self, p: Vec3f, cell_min: f32) -> f64 {
        let c = self.cell_of(p);
        let mut best = f64::MAX;
        for r in 0..self.res {
            self.shell(c, r, &mut best, p);
            if best <= f64::from(r) * f64::from(cell_min) {
                break;
            }
        }
        best
    }
}

fn boundary_falloff(
    unique_count: usize,
    areas: &Areas,
    id_pos: &[Vec3f],
    falloff_amount: f32,
) -> Vec<f64> {
    if falloff_amount <= 0.0 || unique_count == 0 {
        return Vec::new();
    }
    let mut falloff = vec![1.0; unique_count];
    let boundary: Vec<Vec3f> = (0..unique_count)
        .filter(|&id| {
            let frac = if areas.total_area[id] > 0.0 {
                areas.masked_area[id] / areas.total_area[id]
            } else {
                0.0
            };
            let on_excl = !areas.excluded_pos.is_empty() && areas.excluded_pos[id] != 0;
            on_excl || (frac > 0.0 && frac < 1.0)
        })
        .map(|id| id_pos[id])
        .collect();
    if boundary.is_empty() {
        return falloff;
    }
    let mut lo = boundary[0];
    let mut hi = boundary[0];
    for p in &boundary {
        for (axis, &value) in p.iter().enumerate() {
            lo[axis] = lo[axis].min(value);
            hi[axis] = hi[axis].max(value);
        }
    }
    let span = std::array::from_fn(|k| (hi[k] - lo[k]).max(1e-6f32));
    let res = ((boundary.len() as f64).cbrt() * 2.0)
        .ceil()
        .clamp(4.0, 128.0) as i32;
    let cell_min = (span[0] / res as f32)
        .min(span[1] / res as f32)
        .min(span[2] / res as f32);
    let mut grid = BoundaryGrid {
        boundary: &boundary,
        lo,
        span,
        res,
        cells: vec![Vec::new(); (res * res * res) as usize],
    };
    for (i, p) in boundary.iter().enumerate() {
        let c = grid.cell_of(*p);
        let index = grid.index(c[0], c[1], c[2]);
        grid.cells[index].push(i as i32);
    }
    let radius = f64::from(falloff_amount);
    for (id, value) in falloff.iter_mut().enumerate() {
        let best = grid.nearest(id_pos[id], cell_min);
        *value = if best == f64::MAX || radius <= 0.0 {
            1.0
        } else {
            (best / radius).clamp(0.0, 1.0)
        };
    }
    falloff
}

fn sample_grey(
    geometry: &TriSoup,
    vertex_id: &[i32],
    smooth_nrm: &[[f64; 3]],
    blend_nrm: &[[f64; 3]],
    sample: &impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
) -> Vec<f64> {
    let unique_count = smooth_nrm.len();
    let mut grey = vec![0.0f64; unique_count];
    let mut representative = vec![-1i32; unique_count];
    for (i, &vid) in vertex_id.iter().enumerate() {
        if representative[vid as usize] < 0 {
            representative[vid as usize] = i as i32;
        }
    }
    for (vid, value) in grey.iter_mut().enumerate() {
        let rep = representative[vid];
        if rep >= 0 {
            *value = f64::from(sample(
                geometry.pos[rep as usize],
                cast_f(smooth_nrm[vid]),
                cast_f(blend_nrm[vid]),
            ));
        }
    }
    grey
}

struct DisplaceVertex<'a> {
    p: Vec3f,
    vid: usize,
    face_index: usize,
    grey: f64,
    areas: &'a Areas,
    falloff: &'a [f64],
    settings: &'a DisplaceSettings,
    bounds: &'a DisplaceBounds,
    smooth_nrm: [f64; 3],
}

impl DisplaceVertex<'_> {
    fn moved(self) -> Vec3f {
        let face_excluded = !self.areas.user_excluded_face.is_empty()
            && self.areas.user_excluded_face[self.face_index] != 0;
        let sealed_boundary = !face_excluded
            && !self.areas.excluded_pos.is_empty()
            && self.areas.excluded_pos[self.vid] != 0;
        let masked_frac = if self.areas.total_area[self.vid] > 0.0 {
            self.areas.masked_area[self.vid] / self.areas.total_area[self.vid]
        } else {
            0.0
        };
        let centered = if self.settings.symmetric {
            self.grey - 0.5
        } else {
            self.grey
        };
        let ramp = if self.falloff.is_empty() {
            1.0
        } else {
            self.falloff[self.vid]
        };
        let disp = if face_excluded || sealed_boundary {
            0.0
        } else {
            ramp * (1.0 - masked_frac) * centered * f64::from(self.settings.amplitude)
        };
        let mut moved = add_d(cast_d(self.p), scale_d(self.smooth_nrm, disp));
        if masked_frac > 0.0 {
            if self.settings.bottom_angle_limit > 0.0 && moved[2] < f64::from(self.p[2]) {
                moved[2] = f64::from(self.p[2]);
            }
            if self.settings.top_angle_limit > 0.0 && moved[2] > f64::from(self.p[2]) {
                moved[2] = f64::from(self.p[2]);
            }
        }
        if self.settings.no_downward_z && moved[2] < f64::from(self.p[2]) {
            moved[2] = f64::from(self.p[2]);
        }
        if self.settings.no_downward_z
            && f64::from(self.p[2]) <= f64::from(self.bounds.min[2]) + 1e-5
        {
            moved[2] = f64::from(self.p[2]);
        }
        cast_f(moved)
    }
}

/// `apply_displacement` (`TextureBakeDisplace.cpp:20-292`).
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
    let mut dedup = QuantizedPointMap::new(WELD_GRID_GEOMETRY, count.min(1 << 22));
    let mut vertex_id = Vec::with_capacity(count);
    let mut id_pos: Vec<Vec3f> = Vec::new();
    let mut next_id = 0i32;
    for p in &geometry.pos {
        let (id, inserted) = dedup.get_or_insert(*p, next_id);
        if inserted {
            if need_id_positions {
                id_pos.push(*p);
            }
            next_id += 1;
        }
        vertex_id.push(id);
    }
    let unique_count = next_id as usize;
    let areas = accumulate_areas(geometry, &vertex_id, settings, unique_count);
    let blend_nrm = blend_normals(
        &vertex_id,
        unique_count,
        &areas.smooth_nrm,
        settings.blend_normal_smoothing,
    );
    let falloff = boundary_falloff(unique_count, &areas, &id_pos, settings.boundary_falloff);
    let grey = sample_grey(geometry, &vertex_id, &areas.smooth_nrm, &blend_nrm, &sample);
    for (i, &p) in geometry.pos.iter().enumerate() {
        let vid = vertex_id[i] as usize;
        out.pos[i] = DisplaceVertex {
            p,
            vid,
            face_index: i / 3,
            grey: grey[vid],
            areas: &areas,
            falloff: &falloff,
            settings,
            bounds,
            smooth_nrm: areas.smooth_nrm[vid],
        }
        .moved();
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
