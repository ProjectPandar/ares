//! Pipeline stages and run loop (`TextureBakePipeline.cpp:117-403`).

use super::super::decimate::{DecimateRequest, decimate};
use super::super::displace::{DisplaceBounds, apply_displacement};
use super::super::flip::flip_edges_to_height;
use super::super::index::TriSoup;
use super::super::math::{Vec3f, add_f};
use super::super::regularize::regularize_mesh;
use super::super::relocate::relocate_to_contours;
use super::super::repair::{RepairOptions, resolve_t_junctions};
use super::super::subdivide::{SubdivideRequest, SubdivideResult, subdivide};
use super::snap::{clamp_below_bottom, snap_bottom_to_flat};
use super::{
    ColorSampleFn, FACE_NO_COLOUR, FACE_UNPAINTED, PipelineMode, PipelineProgressFn,
    PipelineRequest, PipelineResult, PipelineSettings, report_progress,
};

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
