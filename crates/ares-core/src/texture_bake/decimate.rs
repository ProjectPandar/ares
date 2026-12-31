//! `TextureBakeDecimate.cpp`: quadric error metric decimation with crease quadrics
//! and flat-face harvesting (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_DECIMATION};
use super::math::{Vec3d, cast_d};

pub const DECIMATE_FLIP_DOT: f64 = 0.2;
pub const DECIMATE_CREASE_COS: f64 = 0.5;
pub const DECIMATE_CREASE_WEIGHT: f64 = 1e4;
pub const DECIMATE_MAX_VALENCE: i32 = 64;
pub const DECIMATE_DEFAULT_HARVEST_TOL: f64 = 0.005;

pub type DecimateProgressFn<'a> = dyn FnMut(f64) -> bool + 'a;

#[derive(Clone, Debug, Default)]
pub struct DecimateResult {
    pub geometry: TriSoup,
    pub face_color: Vec<i32>,
    pub locked_over_budget: bool,
    pub target_cost_detail: bool,
}

pub struct DecimateRequest<'a, 'b> {
    pub target_triangles: usize,
    pub harvest_flat: bool,
    pub harvest_tol: f64,
    pub locked_faces: &'a [u8],
    pub on_progress: Option<&'a mut DecimateProgressFn<'b>>,
    pub face_color: &'a [i32],
}

impl Default for DecimateRequest<'_, '_> {
    fn default() -> Self {
        Self {
            target_triangles: 0,
            harvest_flat: true,
            harvest_tol: DECIMATE_DEFAULT_HARVEST_TOL,
            locked_faces: &[],
            on_progress: None,
            face_color: &[],
        }
    }
}

mod collapse;
mod heap;
mod quadric;
mod slots;
mod state;

use quadric::Quadric;
use slots::empty_slots;
use state::Decimator;

pub fn decimate(geometry: &TriSoup, request: DecimateRequest<'_, '_>) -> DecimateResult {
    let n = geometry.pos.len();
    if n < 3 {
        return DecimateResult {
            geometry: geometry.clone(),
            ..DecimateResult::default()
        };
    }
    let mut vert_map = QuantizedPointMap::new(WELD_GRID_DECIMATION, n.min(1 << 22));
    let mut pos: Vec<Vec3d> = Vec::new();
    let mut remap = vec![0i32; n];
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (idx, inserted) = vert_map.get_or_insert(p, pos.len() as i32);
        if inserted {
            pos.push(cast_d(p));
        }
        remap[i] = idx;
    }
    let vert_count = pos.len();
    let face_count = n / 3;
    let faces = remap[..face_count * 3].to_vec();
    if face_count <= request.target_triangles && !request.harvest_flat {
        return DecimateResult {
            geometry: geometry.clone(),
            ..DecimateResult::default()
        };
    }
    let mut locked_vert: Vec<u8> = Vec::new();
    let mut locked_face_count = 0usize;
    if !request.locked_faces.is_empty() {
        locked_vert = vec![0u8; vert_count];
        for (f, &locked) in request.locked_faces.iter().take(face_count).enumerate() {
            if locked == 0 {
                continue;
            }
            locked_face_count += 1;
            for &v in &faces[f * 3..f * 3 + 3] {
                locked_vert[v as usize] = 1;
            }
        }
    }
    let locked_over_budget = !locked_vert.is_empty()
        && face_count > request.target_triangles
        && locked_face_count >= request.target_triangles;
    if locked_over_budget && !request.harvest_flat {
        return DecimateResult {
            geometry: geometry.clone(),
            locked_over_budget: true,
            ..DecimateResult::default()
        };
    }
    let mut state = Decimator {
        pos,
        faces,
        face_count,
        locked_vert,
        quadrics: vec![Quadric::default(); vert_count],
        slots: empty_slots(),
        active: vec![1u8; vert_count],
        version: vec![0u32; vert_count],
        nb_stamp: vec![0u32; vert_count],
        lk_stamp: vec![0u32; vert_count],
        epoch: 1,
        lk_epoch: 1,
        active_faces: face_count,
        heap: Vec::with_capacity(face_count * 3),
        pops: 0,
        stale_pops: 0,
        compactions: 0,
        target_triangles: request.target_triangles,
        harvest_flat: request.harvest_flat,
        harvest_ceil: request.harvest_tol * request.harvest_tol,
        reached_target: locked_over_budget,
        target_cost_detail: false,
        on_progress: request.on_progress,
        face_color: request.face_color,
        locked_over_budget,
    };
    state.quadrics();
    state.creases();
    state.init_slots();
    state.seed_heap();
    state.run_loop();
    state.finish()
}
