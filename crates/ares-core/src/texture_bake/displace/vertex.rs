//! Per-vertex displacement (`TextureBakeDisplace.cpp`).

use super::super::index::TriSoup;
use super::super::math::{Vec3f, add_d, cast_d, cast_f, scale_d};
use super::areas::Areas;
use super::{DisplaceBounds, DisplaceSettings};

pub(super) fn sample_grey(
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

pub(super) struct DisplaceVertex<'a> {
    pub(super) p: Vec3f,
    pub(super) vid: usize,
    pub(super) face_index: usize,
    pub(super) grey: f64,
    pub(super) areas: &'a Areas,
    pub(super) falloff: &'a [f64],
    pub(super) settings: &'a DisplaceSettings,
    pub(super) bounds: &'a DisplaceBounds,
    pub(super) smooth_nrm: [f64; 3],
}

impl DisplaceVertex<'_> {
    pub(super) fn moved(self) -> Vec3f {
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
