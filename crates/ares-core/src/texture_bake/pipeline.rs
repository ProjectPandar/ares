//! `TextureBakePipeline.cpp`: the bake pipeline, bottom clamp/snap and T-junction
//! repair wiring (`3c88cf76` v2.5.5).

use super::decimate::DECIMATE_DEFAULT_HARVEST_TOL;
use super::displace::{DisplaceBounds, DisplaceSettings};
use super::flip::FlipSettings;
use super::index::TriSoup;
use super::math::Vec3f;
use super::regularize::RegularizeOptions;
use super::relocate::RelocateSettings;
use super::subdivide::{SUBDIVIDE_SAFETY_CAP, SubdivideWithinFn};

mod snap;
mod stages;

pub use snap::{clamp_below_bottom, snap_bottom_to_flat};
pub use stages::run_pipeline;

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

pub(super) fn report_progress(
    on_progress: &mut Option<&mut PipelineProgressFn<'_>>,
    stage: &str,
    fraction: f64,
) -> bool {
    match on_progress.as_mut() {
        None => true,
        Some(callback) => callback(stage, fraction),
    }
}
