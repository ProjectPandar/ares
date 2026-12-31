//! Layer options, facet paint data and the build request.

use crate::texture_bake::IndexedTriangleSet;
use serde::{Deserialize, Serialize};

use super::{FacetsAnnotation, Transform3d};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureDisplacementOptions {
    pub displace_border: bool,
    pub smooth_enabled: bool,
    pub smooth_strength: f32,
    pub smooth_iterations: i32,
    pub smooth_skip_border: bool,
    pub pipeline_v2: bool,
    pub v2_refine_mm: f32,
    pub v2_regularize: bool,
    pub v2_max_triangles_k: i32,
    pub v2_relocate: bool,
    pub v2_flip_edges: bool,
    pub color_mix_enabled: bool,
    pub color_despeckle: i32,
    pub color_mix_count: i32,
    #[serde(serialize_with = "super::serialize::slot")]
    pub active_slot: i32,
    #[serde(serialize_with = "super::serialize::panel_mode")]
    pub panel_mode: i32,
}

impl Default for TextureDisplacementOptions {
    fn default() -> Self {
        Self {
            displace_border: true,
            smooth_enabled: false,
            smooth_strength: 0.3,
            smooth_iterations: 2,
            smooth_skip_border: true,
            pipeline_v2: true,
            v2_refine_mm: 0.0,
            v2_regularize: false,
            v2_max_triangles_k: -1,
            v2_relocate: false,
            v2_flip_edges: true,
            color_mix_enabled: true,
            color_despeckle: 2,
            color_mix_count: 8,
            active_slot: 0,
            panel_mode: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TextureDisplacementFacetsData {
    pub slots: [FacetsAnnotation; 8],
}

impl Default for TextureDisplacementFacetsData {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| FacetsAnnotation::default()),
        }
    }
}

pub struct TextureColorRequest<'a> {
    pub quantize: &'a dyn Fn([f32; 3]) -> i32,
    pub quantize_pure: Option<&'a dyn Fn([f32; 3]) -> i32>,
    pub despeckle_passes: i32,
    pub min_color_region_mm2: f32,
    pub out_triangle: Option<&'a mut Vec<u8>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextureBakeStats {
    pub triangles_refined: usize,
    pub triangles_budget: usize,
    pub budget_limited: bool,
}

pub struct BuildTextureDisplacementRequest<'a> {
    pub mesh: &'a IndexedTriangleSet,
    pub layers: &'a [super::TextureDisplacementLayer],
    pub facets: &'a TextureDisplacementFacetsData,
    pub options: &'a TextureDisplacementOptions,
    pub volume_to_world: &'a Transform3d,
    pub resting_drop: f32,
    pub anchor: Option<[f64; 3]>,
    pub color: Option<TextureColorRequest<'a>>,
    pub stats: Option<&'a mut TextureBakeStats>,
    pub progress: Option<&'a mut dyn FnMut(i32) -> bool>,
}
