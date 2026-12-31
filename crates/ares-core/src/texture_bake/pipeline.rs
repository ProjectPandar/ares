//! `TextureBakePipeline.cpp`: the bake pipeline, bottom clamp/snap and T-junction
//! repair wiring (`3c88cf76` v2.5.5).

use std::collections::HashMap;

use super::decimate::{DECIMATE_DEFAULT_HARVEST_TOL, decimate};
use super::displace::{DisplaceBounds, DisplaceSettings, apply_displacement};
use super::flip::{FlipSettings, flip_edges_to_height};
use super::index::{TriSoup, WELD_GRID_DECIMATION};
use super::math::{Vec3f, add_f, cast_d, cross_f, dot_d, norm_f, squared_norm_d, sub_f};
use super::regularize::{RegularizeOptions, regularize_mesh};
use super::relocate::{RelocateSettings, relocate_to_contours};
use super::repair::{RepairOptions, resolve_t_junctions};
use super::subdivide::{SUBDIVIDE_SAFETY_CAP, SubdivideWithinFn, subdivide};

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

#[inline]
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
        let mut dirty = false;
        for k in 0..3 {
            if geometry.pos[t + k][2] < bottom_z {
                geometry.pos[t + k][2] = bottom_z;
                dirty = true;
            }
        }
        if dirty {
            let mut n = cross_f(
                sub_f(geometry.pos[t + 1], geometry.pos[t]),
                sub_f(geometry.pos[t + 2], geometry.pos[t]),
            );
            let len = norm_f(n);
            n = if len > 0.0 {
                [n[0] / len, n[1] / len, n[2] / len]
            } else {
                [0.0, 0.0, 1.0]
            };
            geometry.nrm[t] = n;
            geometry.nrm[t + 1] = n;
            geometry.nrm[t + 2] = n;
        }
        t += 3;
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

pub fn snap_bottom_to_flat(geometry: &mut TriSoup, bottom_z: f32, tol: f64) -> usize {
    let vert_count = geometry.pos.len();
    let tri_count = vert_count / 3;
    if tri_count == 0 || tol <= 0.0 {
        return 0;
    }
    let mut weld: HashMap<(i64, i64, i64), i32> = HashMap::new();
    let mut vid = vec![0i32; vert_count];
    let mut unique = 0i32;
    for i in 0..vert_count {
        let key = point_key(geometry.pos[i], WELD_GRID_DECIMATION);
        let inserted = !weld.contains_key(&key);
        vid[i] = *weld.entry(key).or_insert(unique);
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
    for i in 0..vert_count {
        let id = vid[i] as usize;
        inc[(start[id] + cursor[id]) as usize] = i as u32;
        cursor[id] += 1;
    }
    let fold_cos = (75.0 * std::f64::consts::PI / 180.0).cos();
    let mut dirty_tri = vec![0u8; tri_count];
    for id in 0..unique as usize {
        let z = geometry.pos[inc[start[id] as usize] as usize][2];
        if z == bottom_z || (f64::from(z) - f64::from(bottom_z)).abs() > tol {
            continue;
        }
        let mut ok = true;
        let mut k = start[id];
        while k < start[id + 1] && ok {
            let t = (inc[k as usize] as usize) / 3;
            let mut p = [
                geometry.pos[t * 3],
                geometry.pos[t * 3 + 1],
                geometry.pos[t * 3 + 2],
            ];
            for v in 0..3 {
                if vid[t * 3 + v] == id as i32 {
                    p[v][2] = bottom_z;
                }
            }
            let on = cast_d(cross_f(
                sub_f(geometry.pos[t * 3 + 1], geometry.pos[t * 3]),
                sub_f(geometry.pos[t * 3 + 2], geometry.pos[t * 3]),
            ));
            let nn = cast_d(cross_f(sub_f(p[1], p[0]), sub_f(p[2], p[0])));
            let o2 = squared_norm_d(on);
            let n2 = squared_norm_d(nn);
            if n2 < 1e-20 {
                ok = false;
                break;
            }
            if o2 < 1e-20 {
                k += 1;
                continue;
            }
            let dot = dot_d(on, nn);
            if dot < 0.0 || dot * dot < fold_cos * fold_cos * o2 * n2 {
                ok = false;
            }
            k += 1;
        }
        if !ok {
            continue;
        }
        for k in start[id]..start[id + 1] {
            let idx = inc[k as usize] as usize;
            geometry.pos[idx][2] = bottom_z;
            dirty_tri[idx / 3] = 1;
        }
    }
    let mut dirty = 0usize;
    for t in 0..tri_count {
        if dirty_tri[t] == 0 {
            continue;
        }
        dirty += 1;
        let mut n = cross_f(
            sub_f(geometry.pos[t * 3 + 1], geometry.pos[t * 3]),
            sub_f(geometry.pos[t * 3 + 2], geometry.pos[t * 3]),
        );
        let len = norm_f(n);
        n = if len > 0.0 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        geometry.nrm[t * 3] = n;
        geometry.nrm[t * 3 + 1] = n;
        geometry.nrm[t * 3 + 2] = n;
    }
    dirty
}

#[expect(
    clippy::too_many_arguments,
    clippy::excessive_nesting,
    reason = "port of run_pipeline in TextureBakePipeline.cpp"
)]
pub fn run_pipeline(
    input: &TriSoup,
    sample: impl Fn(Vec3f, Vec3f, Vec3f) -> f32,
    settings: &PipelineSettings,
    bounds: &DisplaceBounds,
    mode: PipelineMode,
    face_excluded: &[u8],
    mut on_progress: Option<&mut PipelineProgressFn<'_>>,
    color_sample: Option<&ColorSampleFn<'_>>,
) -> PipelineResult {
    let mut result = PipelineResult::default();
    if input.pos.is_empty() {
        result.geometry = input.clone();
        return result;
    }
    let sample_fn = |p: Vec3f, n: Vec3f, b: Vec3f| sample(p, n, b);

    let mut sub = {
        let mut progress = |f: f64, _triangles: usize, _longest: f64| -> bool {
            report_progress(&mut on_progress, "subdivide", f)
        };
        subdivide(
            input,
            settings.refine_length,
            face_excluded,
            false,
            settings.safety_cap,
            Some(&mut progress),
            settings.paint_within.as_deref(),
        )
    };
    result.safety_cap_hit = sub.safety_cap_hit;
    if !report_progress(&mut on_progress, "subdivide", 1.0) {
        result.canceled = true;
        return result;
    }

    if settings.regularize {
        let mut ropts = settings.regularize_opts.clone();
        ropts.preserve_excluded = settings.preserve_untextured;
        let reg = regularize_mesh(
            &sub.geometry,
            &sub.face_parent_id,
            settings.refine_length,
            &ropts,
        );
        result.collapse_count = reg.collapse_count;
        if !report_progress(&mut on_progress, "regularize", 1.0) {
            result.canceled = true;
            return result;
        }
        if reg.collapse_count > 0 {
            let mut excl = Vec::new();
            if !reg.geometry.exclude_weight.is_empty() {
                let tri_count = reg.geometry.pos.len() / 3;
                excl.resize(tri_count, 0u8);
                for t in 0..tri_count {
                    excl[t] = u8::from(reg.geometry.exclude_weight[t * 3] > 0.99f32);
                }
            }
            let mut progress = |f: f64, _triangles: usize, _longest: f64| -> bool {
                report_progress(&mut on_progress, "re-subdivide", f)
            };
            sub = subdivide(
                &reg.geometry,
                settings.refine_length * settings.regularize_second_pass_mul,
                &excl,
                false,
                settings.safety_cap,
                Some(&mut progress),
                settings.paint_within.as_deref(),
            );
            result.safety_cap_hit = result.safety_cap_hit || sub.safety_cap_hit;
            let mut composed = vec![0i32; sub.face_parent_id.len()];
            for (i, slot) in composed.iter_mut().enumerate() {
                let mid = sub.face_parent_id[i];
                *slot = if mid >= 0 && (mid as usize) < reg.face_parent_id.len() {
                    reg.face_parent_id[mid as usize]
                } else {
                    -1
                };
            }
            sub.face_parent_id = composed;
        } else {
            sub.geometry = reg.geometry;
            sub.face_parent_id = reg.face_parent_id;
        }
    }

    if let Some(painted) = settings.painted.as_ref() {
        let nf = sub.geometry.pos.len() / 3;
        let have_w = !sub.geometry.exclude_weight.is_empty();
        let mut unpainted = vec![0u8; nf];
        for t in 0..nf {
            if have_w && sub.geometry.exclude_weight[t * 3] > 0.99f32 {
                continue;
            }
            let a = sub.geometry.pos[t * 3];
            let b = sub.geometry.pos[t * 3 + 1];
            let c = sub.geometry.pos[t * 3 + 2];
            let sum = add_f(add_f(a, b), c);
            let centroid = [sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0];
            if !painted(centroid) {
                unpainted[t] = 1;
            }
        }
        let switched = unpainted.iter().filter(|&&u| u != 0).count();
        if switched > 0 {
            if sub.geometry.exclude_weight.is_empty() {
                sub.geometry.exclude_weight.clear();
                sub.geometry
                    .exclude_weight
                    .resize(sub.geometry.pos.len(), 0.0);
            }
            for t in 0..nf {
                if unpainted[t] != 0 {
                    sub.geometry.exclude_weight[t * 3] = 1.0;
                    sub.geometry.exclude_weight[t * 3 + 1] = 1.0;
                    sub.geometry.exclude_weight[t * 3 + 2] = 1.0;
                }
            }
        }
        if !report_progress(&mut on_progress, "paint", 1.0) {
            result.canceled = true;
            return result;
        }
    }

    if settings.relocate {
        let mut locked = Vec::new();
        if settings.preserve_untextured && !sub.geometry.exclude_weight.is_empty() {
            let n = sub.geometry.pos.len() / 3;
            locked.resize(n, 0u8);
            for t in 0..n {
                locked[t] = u8::from(sub.geometry.exclude_weight[t * 3] > 0.99f32);
            }
        }
        let rel = relocate_to_contours(&sub.geometry, sample_fn, &settings.relocate_opts, &locked);
        sub.geometry = rel.geometry;
    }

    if settings.flip_edges {
        let mut locked = Vec::new();
        if settings.preserve_untextured && !sub.geometry.exclude_weight.is_empty() {
            let n = sub.geometry.pos.len() / 3;
            locked.resize(n, 0u8);
            for t in 0..n {
                locked[t] = u8::from(sub.geometry.exclude_weight[t * 3] > 0.99f32);
            }
        }
        let fl = flip_edges_to_height(
            &sub.geometry,
            &sub.face_parent_id,
            sample_fn,
            &settings.flip_opts,
            &locked,
        );
        sub.geometry = fl.geometry;
        sub.face_parent_id = fl.face_parent_id;
        if !report_progress(&mut on_progress, "align edges", 1.0) {
            result.canceled = true;
            return result;
        }
    }

    let mut displaced = apply_displacement(&sub.geometry, sample_fn, &settings.displace, bounds);
    if !report_progress(&mut on_progress, "displace", 1.0) {
        result.canceled = true;
        return result;
    }

    if let Some(color_sample) = color_sample {
        let nf = displaced.pos.len() / 3;
        result.face_color.clear();
        result.face_color.resize(nf, FACE_UNPAINTED);
        let have_w = !displaced.exclude_weight.is_empty();
        for t in 0..nf {
            if have_w
                && (displaced.exclude_weight[t * 3]
                    + displaced.exclude_weight[t * 3 + 1]
                    + displaced.exclude_weight[t * 3 + 2])
                    / 3.0f32
                    > 0.99f32
            {
                continue;
            }
            let a = displaced.pos[t * 3];
            let b = displaced.pos[t * 3 + 1];
            let c = displaced.pos[t * 3 + 2];
            let sum = add_f(add_f(a, b), c);
            let centroid = [sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0];
            let sampled = color_sample(centroid, displaced.nrm[t * 3]);
            result.face_color[t] = if sampled >= 0 {
                sampled
            } else {
                FACE_NO_COLOUR
            };
        }
    }

    let mut parent = std::mem::take(&mut sub.face_parent_id);
    let displaced_before_decimate = displaced.pos.len() / 3;
    if mode == PipelineMode::Export {
        let mut locked = Vec::new();
        let mut preserved = 0usize;
        if settings.preserve_untextured && !displaced.exclude_weight.is_empty() {
            let n = displaced.pos.len() / 3;
            locked.resize(n, 0u8);
            for t in 0..n {
                locked[t] = u8::from(
                    (displaced.exclude_weight[t * 3]
                        + displaced.exclude_weight[t * 3 + 1]
                        + displaced.exclude_weight[t * 3 + 2])
                        / 3.0f32
                        > 0.99f32,
                );
            }
            preserved = locked.iter().filter(|&&l| l == 1).count();
        }
        let target = settings.max_triangles + preserved;
        let over_budget = displaced.pos.len() / 3 > target;
        let harvest_only = !over_budget && settings.harvest_flat && displaced.pos.len() / 3 > 0;
        if over_budget || harvest_only {
            let before = displaced.pos.len() / 3;
            let mut progress =
                |f: f64| -> bool { report_progress(&mut on_progress, "decimate", f) };
            let dec = decimate(
                &displaced,
                if over_budget { target } else { before },
                settings.harvest_flat,
                settings.harvest_tol,
                &locked,
                Some(&mut progress),
                &result.face_color,
            );
            result.locked_over_budget = dec.locked_over_budget;
            result.budget_limited = dec.target_cost_detail;
            result.simplified = dec.target_cost_detail;
            displaced = dec.geometry;
            result.face_color = dec.face_color;
            parent.clear();
        }
        result.triangles_refined = displaced_before_decimate;
        result.triangles_budget = target;
        if !report_progress(&mut on_progress, "decimate", 1.0) {
            result.canceled = true;
            return result;
        }
    }

    {
        let clamped = settings.clamp_below_plate || settings.displace.bottom_angle_limit > 0.0f32;
        if clamped {
            clamp_below_bottom(&mut displaced, bounds.min[2]);
        }
        if settings.bottom_snap_tol > 0.0 {
            snap_bottom_to_flat(&mut displaced, bounds.min[2], settings.bottom_snap_tol);
        }
    }

    if mode == PipelineMode::Export && parent.is_empty() {
        displaced = resolve_t_junctions(
            &displaced,
            &RepairOptions::default(),
            Some(&mut result.face_color),
        );
    }

    result.geometry = displaced;
    result.face_parent_id = parent;
    result
}
