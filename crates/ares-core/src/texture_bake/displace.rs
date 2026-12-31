//! `TextureBakeDisplace.cpp:20-292`: smooth-normal displacement along the sampled height.

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::math::{Vec3f, cross_f, normalize_f, sub_f};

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

mod areas;
mod falloff;
mod vertex;

use areas::{accumulate_areas, blend_normals};
use falloff::boundary_falloff;
use vertex::{DisplaceVertex, sample_grey};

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
