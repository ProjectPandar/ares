//! `TextureBakePipeline.cpp`: the bake pipeline, bottom clamp/snap and T-junction
//! repair wiring (`3c88cf76` v2.5.5).

use super::decimate::{DECIMATE_DEFAULT_HARVEST_TOL, DecimateRequest, decimate};
use super::displace::{DisplaceBounds, DisplaceSettings, apply_displacement};
use super::flip::{FlipSettings, flip_edges_to_height};
use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_DECIMATION};
use super::math::{Vec3f, add_f, cast_d, cross_f, dot_d, norm_f, squared_norm_d, sub_f};
use super::regularize::{RegularizeOptions, regularize_mesh};
use super::relocate::{RelocateSettings, relocate_to_contours};
use super::repair::{RepairOptions, resolve_t_junctions};
use super::subdivide::{
    SUBDIVIDE_SAFETY_CAP, SubdivideRequest, SubdivideResult, SubdivideWithinFn, subdivide,
};

pub const FACE_UNPAINTED: i32 = -1;
pub const FACE_NO_COLOUR: i32 = -2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipelineMode {
    Bake,
    Export,
}

pub struct PipelineSettings {
    pub refine_length: f64,
    pub regularize: bool,
    pub regularize_opts: RegularizeOptions,
    pub regularize_second_pass_mul: f64,
    pub relocate: bool,
    pub relocate_opts: RelocateSettings,
    pub flip_edges: bool,
    pub flip_opts: FlipSettings,
    pub displace: DisplaceSettings,
    pub painted: Option<Box<dyn Fn(Vec3f) -> bool>>,
    pub paint_within: Option<Box<SubdivideWithinFn<'static>>>,
    pub max_triangles: usize,
    pub harvest_flat: bool,
    pub harvest_tol: f64,
    pub preserve_untextured: bool,
    pub clamp_below_plate: bool,
    pub bottom_snap_tol: f64,
    pub safety_cap: i32,
}

impl Default for PipelineSettings {
    fn default() -> Self {
        Self {
            refine_length: 1.0,
            regularize: true,
            regularize_opts: RegularizeOptions::default(),
            regularize_second_pass_mul: 1.1,
            relocate: false,
            relocate_opts: RelocateSettings::default(),
            flip_edges: true,
            flip_opts: FlipSettings::default(),
            displace: DisplaceSettings::default(),
            painted: None,
            paint_within: None,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: DECIMATE_DEFAULT_HARVEST_TOL,
            preserve_untextured: true,
            clamp_below_plate: false,
            bottom_snap_tol: 0.1,
            safety_cap: SUBDIVIDE_SAFETY_CAP,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PipelineResult {
    pub geometry: TriSoup,
    pub face_color: Vec<i32>,
    pub face_parent_id: Vec<i32>,
    pub safety_cap_hit: bool,
    pub locked_over_budget: bool,
    pub collapse_count: usize,
    pub canceled: bool,
    pub triangles_refined: usize,
    pub triangles_budget: usize,
    pub budget_limited: bool,
    pub simplified: bool,
}

pub type PipelineProgressFn<'a> = dyn FnMut(&str, f64) -> bool + 'a;
pub type ColorSampleFn<'a> = dyn Fn(Vec3f, Vec3f) -> i32 + 'a;

pub struct PipelineRequest<'a, 'b> {
    pub settings: &'a PipelineSettings,
    pub bounds: &'a DisplaceBounds,
    pub mode: PipelineMode,
    pub face_excluded: &'a [u8],
    pub on_progress: Option<&'a mut PipelineProgressFn<'b>>,
    pub color_sample: Option<&'a ColorSampleFn<'b>>,
}

fn report_progress(
    on_progress: &mut Option<&mut PipelineProgressFn<'_>>,
    stage: &str,
    fraction: f64,
) -> bool {
    match on_progress.as_mut() {
        None => true,
        Some(callback) => callback(stage, fraction),
    }
}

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

fn locked_faces(exclude_weight: &[f32], tri_count: usize) -> Vec<u8> {
    if exclude_weight.is_empty() {
        return Vec::new();
    }
    let mut locked = vec![0u8; tri_count];
    for (t, slot) in locked.iter_mut().enumerate() {
        *slot = u8::from(exclude_weight[t * 3] > 0.99f32);
    }
    locked
}

fn averaged_locked_faces(exclude_weight: &[f32], tri_count: usize) -> Vec<u8> {
    if exclude_weight.is_empty() {
        return Vec::new();
    }
    let mut locked = vec![0u8; tri_count];
    for (t, slot) in locked.iter_mut().enumerate() {
        let avg = (exclude_weight[t * 3] + exclude_weight[t * 3 + 1] + exclude_weight[t * 3 + 2])
            / 3.0f32;
        *slot = u8::from(avg > 0.99f32);
    }
    locked
}

struct PipelineRun<'a, 'b> {
    settings: &'a PipelineSettings,
    bounds: &'a DisplaceBounds,
    mode: PipelineMode,
    face_excluded: &'a [u8],
    on_progress: Option<&'a mut PipelineProgressFn<'b>>,
    color_sample: Option<&'a ColorSampleFn<'b>>,
    sample: &'a dyn Fn(Vec3f, Vec3f, Vec3f) -> f32,
    result: PipelineResult,
    sub: SubdivideResult,
    parent: Vec<i32>,
    displaced: TriSoup,
}

impl PipelineRun<'_, '_> {
    fn report(&mut self, stage: &str, fraction: f64) -> bool {
        report_progress(&mut self.on_progress, stage, fraction)
    }

    fn cancel(&mut self) -> PipelineResult {
        self.result.canceled = true;
        std::mem::take(&mut self.result)
    }

    fn refine(&mut self, input: &TriSoup) -> bool {
        let mut on_progress = self.on_progress.take();
        let mut progress = |f: f64, _triangles: usize, _longest: f64| -> bool {
            report_progress(&mut on_progress, "subdivide", f)
        };
        let request = SubdivideRequest {
            max_edge_length: self.settings.refine_length,
            face_excluded: self.face_excluded,
            fast: false,
            safety_cap: self.settings.safety_cap,
            on_progress: Some(&mut progress),
            within: self.settings.paint_within.as_deref(),
        };
        self.sub = subdivide(input, request);
        self.on_progress = on_progress;
        self.result.safety_cap_hit = self.sub.safety_cap_hit;
        self.report("subdivide", 1.0)
    }

    fn regularize(&mut self) -> bool {
        let mut ropts = self.settings.regularize_opts.clone();
        ropts.preserve_excluded = self.settings.preserve_untextured;
        let reg = regularize_mesh(
            &self.sub.geometry,
            &self.sub.face_parent_id,
            self.settings.refine_length,
            &ropts,
        );
        self.result.collapse_count = reg.collapse_count;
        if !self.report("regularize", 1.0) {
            return false;
        }
        if reg.collapse_count > 0 {
            let excl = exclude_flags(&reg.geometry.exclude_weight, reg.geometry.pos.len() / 3);
            let mut on_progress = self.on_progress.take();
            let mut progress = |f: f64, _triangles: usize, _longest: f64| -> bool {
                report_progress(&mut on_progress, "re-subdivide", f)
            };
            let request = SubdivideRequest {
                max_edge_length: self.settings.refine_length
                    * self.settings.regularize_second_pass_mul,
                face_excluded: &excl,
                fast: false,
                safety_cap: self.settings.safety_cap,
                on_progress: Some(&mut progress),
                within: self.settings.paint_within.as_deref(),
            };
            self.sub = subdivide(&reg.geometry, request);
            self.on_progress = on_progress;
            self.result.safety_cap_hit = self.result.safety_cap_hit || self.sub.safety_cap_hit;
            let composed = self
                .sub
                .face_parent_id
                .iter()
                .map(|&mid| compose_parent(mid, &reg.face_parent_id))
                .collect();
            self.sub.face_parent_id = composed;
        } else {
            self.sub.geometry = reg.geometry;
            self.sub.face_parent_id = reg.face_parent_id;
        }
        true
    }

    fn paint(&mut self) -> bool {
        let Some(painted) = self.settings.painted.as_ref() else {
            return true;
        };
        let nf = self.sub.geometry.pos.len() / 3;
        let have_w = !self.sub.geometry.exclude_weight.is_empty();
        let unpainted: Vec<u8> = (0..nf)
            .map(|t| {
                if have_w && self.sub.geometry.exclude_weight[t * 3] > 0.99f32 {
                    return 0;
                }
                let a = self.sub.geometry.pos[t * 3];
                let b = self.sub.geometry.pos[t * 3 + 1];
                let c = self.sub.geometry.pos[t * 3 + 2];
                let sum = add_f(add_f(a, b), c);
                let centroid = [sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0];
                u8::from(!painted(centroid))
            })
            .collect();
        if unpainted.iter().any(|&u| u != 0) {
            if self.sub.geometry.exclude_weight.is_empty() {
                self.sub
                    .geometry
                    .exclude_weight
                    .resize(self.sub.geometry.pos.len(), 0.0);
            }
            switch_off_paint(&mut self.sub.geometry, &unpainted);
        }
        self.report("paint", 1.0)
    }

    fn relocate(&mut self) {
        if !self.settings.relocate {
            return;
        }
        let locked = if self.settings.preserve_untextured {
            locked_faces(
                &self.sub.geometry.exclude_weight,
                self.sub.geometry.pos.len() / 3,
            )
        } else {
            Vec::new()
        };
        let rel = relocate_to_contours(
            &self.sub.geometry,
            self.sample,
            &self.settings.relocate_opts,
            &locked,
        );
        self.sub.geometry = rel.geometry;
    }

    fn flip(&mut self) -> bool {
        if !self.settings.flip_edges {
            return true;
        }
        let locked = if self.settings.preserve_untextured {
            locked_faces(
                &self.sub.geometry.exclude_weight,
                self.sub.geometry.pos.len() / 3,
            )
        } else {
            Vec::new()
        };
        let fl = flip_edges_to_height(
            &self.sub.geometry,
            &self.sub.face_parent_id,
            self.sample,
            &self.settings.flip_opts,
            &locked,
        );
        self.sub.geometry = fl.geometry;
        self.sub.face_parent_id = fl.face_parent_id;
        self.report("align edges", 1.0)
    }

    fn displace(&mut self) -> bool {
        self.displaced = apply_displacement(
            &self.sub.geometry,
            self.sample,
            &self.settings.displace,
            self.bounds,
        );
        self.report("displace", 1.0)
    }

    fn color(&mut self) {
        let Some(color_sample) = self.color_sample else {
            return;
        };
        let nf = self.displaced.pos.len() / 3;
        self.result.face_color = (0..nf)
            .map(|t| {
                if face_excluded_avg(&self.displaced.exclude_weight, t) {
                    return FACE_UNPAINTED;
                }
                let a = self.displaced.pos[t * 3];
                let b = self.displaced.pos[t * 3 + 1];
                let c = self.displaced.pos[t * 3 + 2];
                let sum = add_f(add_f(a, b), c);
                let centroid = [sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0];
                let sampled = color_sample(centroid, self.displaced.nrm[t * 3]);
                if sampled >= 0 {
                    sampled
                } else {
                    FACE_NO_COLOUR
                }
            })
            .collect();
    }

    fn decimate(&mut self) -> bool {
        self.result.triangles_refined = self.displaced.pos.len() / 3;
        let mut locked = Vec::new();
        let mut preserved = 0usize;
        if self.settings.preserve_untextured {
            locked =
                averaged_locked_faces(&self.displaced.exclude_weight, self.displaced.pos.len() / 3);
            preserved = locked.iter().filter(|&&l| l == 1).count();
        }
        let target = self.settings.max_triangles + preserved;
        self.result.triangles_budget = target;
        let over_budget = self.displaced.pos.len() / 3 > target;
        let harvest_only =
            !over_budget && self.settings.harvest_flat && self.displaced.pos.len() / 3 > 0;
        if over_budget || harvest_only {
            let before = self.displaced.pos.len() / 3;
            let mut on_progress = self.on_progress.take();
            let mut progress =
                |f: f64| -> bool { report_progress(&mut on_progress, "decimate", f) };
            let request = DecimateRequest {
                target_triangles: if over_budget { target } else { before },
                harvest_flat: self.settings.harvest_flat,
                harvest_tol: self.settings.harvest_tol,
                locked_faces: &locked,
                on_progress: Some(&mut progress),
                face_color: &self.result.face_color,
            };
            let dec = decimate(&self.displaced, request);
            self.on_progress = on_progress;
            self.result.locked_over_budget = dec.locked_over_budget;
            self.result.budget_limited = dec.target_cost_detail;
            self.result.simplified = dec.target_cost_detail;
            self.displaced = dec.geometry;
            self.result.face_color = dec.face_color;
            self.parent.clear();
        }
        self.report("decimate", 1.0)
    }

    fn bottom(&mut self) {
        let clamped =
            self.settings.clamp_below_plate || self.settings.displace.bottom_angle_limit > 0.0;
        if clamped {
            clamp_below_bottom(&mut self.displaced, self.bounds.min[2]);
        }
        if self.settings.bottom_snap_tol > 0.0 {
            snap_bottom_to_flat(
                &mut self.displaced,
                self.bounds.min[2],
                self.settings.bottom_snap_tol,
            );
        }
    }

    fn run(mut self, input: &TriSoup) -> PipelineResult {
        if input.pos.is_empty() {
            self.result.geometry = input.clone();
            return self.result;
        }
        if !self.refine(input) {
            return self.cancel();
        }
        if self.settings.regularize && !self.regularize() {
            return self.cancel();
        }
        if !self.paint() {
            return self.cancel();
        }
        self.relocate();
        if !self.flip() {
            return self.cancel();
        }
        if !self.displace() {
            return self.cancel();
        }
        self.color();
        self.parent = std::mem::take(&mut self.sub.face_parent_id);
        if self.mode == PipelineMode::Export && !self.decimate() {
            return self.cancel();
        }
        self.bottom();
        if self.mode == PipelineMode::Export && self.parent.is_empty() {
            self.displaced = resolve_t_junctions(
                &self.displaced,
                &RepairOptions::default(),
                Some(&mut self.result.face_color),
            );
        }
        self.result.geometry = self.displaced;
        self.result.face_parent_id = self.parent;
        self.result
    }
}

fn compose_parent(mid: i32, parents: &[i32]) -> i32 {
    if mid >= 0 && (mid as usize) < parents.len() {
        parents[mid as usize]
    } else {
        -1
    }
}

fn switch_off_paint(geometry: &mut TriSoup, unpainted: &[u8]) {
    for (t, &u) in unpainted.iter().enumerate() {
        if u != 0 {
            geometry.exclude_weight[t * 3..t * 3 + 3].fill(1.0);
        }
    }
}

fn face_excluded_avg(weights: &[f32], t: usize) -> bool {
    if weights.is_empty() {
        return false;
    }
    (weights[t * 3] + weights[t * 3 + 1] + weights[t * 3 + 2]) / 3.0f32 > 0.99f32
}

fn exclude_flags(weights: &[f32], tri_count: usize) -> Vec<u8> {
    if weights.is_empty() {
        return Vec::new();
    }
    (0..tri_count)
        .map(|t| u8::from(weights[t * 3] > 0.99f32))
        .collect()
}

pub fn run_pipeline(
    input: &TriSoup,
    sample: impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    request: PipelineRequest<'_, '_>,
) -> PipelineResult {
    let sample_fn = |p: Vec3f, n: Vec3f, b: Vec3f| sample(p, n, b);
    let run = PipelineRun {
        settings: request.settings,
        bounds: request.bounds,
        mode: request.mode,
        face_excluded: request.face_excluded,
        on_progress: request.on_progress,
        color_sample: request.color_sample,
        sample: &sample_fn,
        result: PipelineResult::default(),
        sub: SubdivideResult::default(),
        parent: Vec::new(),
        displaced: TriSoup::default(),
    };
    run.run(input)
}
