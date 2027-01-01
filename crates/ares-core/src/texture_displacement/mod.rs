//! `libslic3r/TextureDisplacement` slice 3: height image decode, sampling, projections, blending.

pub(crate) mod build;
mod color_ops;
mod detail;
mod frame;
mod image;
mod palette;
mod png;
mod sampling;
mod serialize;
mod shader_texture;
mod types;

pub use crate::Transform3d;
pub use crate::project::facets_annotation::FacetsAnnotation;
pub use build::build_texture_displacement;
pub use detail::{analyze_texture_detail, recommend_v2_resolution};
pub use frame::{
    texture_displacement_bake_frame, texture_displacement_patch_frame,
    texture_displacement_vertex_normals, texture_displacement_volume_to_world,
};
pub use palette::{
    MixTarget, PaletteQuantizer, PrintableColor, make_palette, make_palette_quantizer, mix_targets,
    palette_filaments, pick_mixes, rank_mixes, texture_color_palette,
};
pub use sampling::{
    LayerPoint, TexelTap, UvTransform, apply_uv_transform, blend_displacement, box_projection_axes,
    project_cylindrical, project_planar, project_spherical, project_uv_projective,
    sample_layer_color, sample_layer_height, triplanar_weights,
};
use serde::{Deserialize, Serialize};
pub use shader_texture::layer_texture_rgba;
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};
pub use types::{
    BuildTextureDisplacementRequest, TextureBakeStats, TextureColorRequest,
    TextureDisplacementFacetsData, TextureDisplacementOptions,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureTileMethod {
    Repeat,
    MirroredRepeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureProjectionMethod {
    Triplanar,
    Cylindrical,
    Spherical,
    Lscm,
    ViewProjected,
    ModelUv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureBlendMode {
    Add,
    Subtract,
    Multiply,
    Divide,
    Override,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextureAdjustments {
    pub brightness: f32,
    pub contrast: f32,
    pub sharpness: f32,
    pub blur: f32,
    pub hue_deg: f32,
}

impl TextureAdjustments {
    pub fn identity(&self) -> bool {
        self.brightness == 0.0
            && self.contrast == 0.0
            && self.sharpness == 0.0
            && self.blur == 0.0
            && self.hue_deg == 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(into = "[f32; 4]", from = "[f32; 4]")]
pub struct TextureIsland {
    pub offset: [f32; 2],
    pub rotation_deg: f32,
    pub scale: f32,
}

impl From<TextureIsland> for [f32; 4] {
    fn from(island: TextureIsland) -> Self {
        [
            island.offset[0],
            island.offset[1],
            island.rotation_deg,
            island.scale,
        ]
    }
}

impl From<[f32; 4]> for TextureIsland {
    fn from([x, y, rotation_deg, scale]: [f32; 4]) -> Self {
        Self {
            offset: [x, y],
            rotation_deg,
            scale,
        }
    }
}

impl Default for TextureIsland {
    fn default() -> Self {
        Self {
            offset: [0.0, 0.0],
            rotation_deg: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureDisplacementLayer {
    #[serde(serialize_with = "serialize::slot")]
    pub slot: i32,
    pub name: String,
    pub path: String,
    pub path_in_3mf: String,
    #[serde(skip)]
    pub image_data: Option<Arc<LayerImage>>,
    pub image_crc32: u32,
    pub depth_mm: f32,
    pub tiling_scale: f32,
    pub rotation_deg: f32,
    pub offset: [f32; 2],
    pub invert: bool,
    pub midlevel: f32,
    pub smoothing: f32,
    pub edge_smoothing: bool,
    pub edge_smoothing_amount: f32,
    pub auto_connect_islands: bool,
    pub tile_enabled: bool,
    #[serde(
        serialize_with = "serialize::tile_method",
        deserialize_with = "serialize::deserialize_tile_method"
    )]
    pub tile_method: TextureTileMethod,
    #[serde(
        serialize_with = "serialize::projection_method",
        deserialize_with = "serialize::deserialize_projection_method"
    )]
    pub projection_method: TextureProjectionMethod,
    pub view_project_right: [f32; 3],
    pub view_project_up: [f32; 3],
    pub view_project_projective: bool,
    pub view_project_matrix: [f32; 12],
    #[serde(skip)]
    pub preview_adjust: TextureAdjustments,
    #[serde(
        serialize_with = "serialize::blend_mode",
        deserialize_with = "serialize::deserialize_blend_mode"
    )]
    pub blend_mode: TextureBlendMode,
    pub color_enabled: bool,
    pub lscm_seam_angle_deg: f32,
    pub island_padding_mm: f32,
    #[serde(
        serialize_with = "serialize::seam_edges",
        deserialize_with = "serialize::deserialize_seam_edges"
    )]
    pub lscm_seam_edges: Vec<(i32, i32)>,
    #[serde(
        serialize_with = "serialize::islands",
        deserialize_with = "serialize::deserialize_islands"
    )]
    pub islands: Vec<TextureIsland>,
    pub island_groups: Vec<i32>,
    #[serde(
        serialize_with = "serialize::uv_overrides",
        deserialize_with = "serialize::deserialize_uv_overrides"
    )]
    pub lscm_uv_overrides: Vec<(i32, [f32; 2])>,
}

impl Default for TextureDisplacementLayer {
    fn default() -> Self {
        Self {
            slot: -1,
            name: String::new(),
            path: String::new(),
            path_in_3mf: String::new(),
            image_data: None,
            image_crc32: 0,
            depth_mm: 0.4,
            tiling_scale: 12.5,
            rotation_deg: 0.0,
            offset: [0.0, 0.0],
            invert: false,
            midlevel: 0.0,
            smoothing: 0.0,
            edge_smoothing: false,
            edge_smoothing_amount: 0.5,
            auto_connect_islands: true,
            tile_enabled: true,
            tile_method: TextureTileMethod::Repeat,
            projection_method: TextureProjectionMethod::Triplanar,
            view_project_right: [1.0, 0.0, 0.0],
            view_project_up: [0.0, 1.0, 0.0],
            view_project_projective: false,
            view_project_matrix: [0.0; 12],
            preview_adjust: TextureAdjustments::default(),
            blend_mode: TextureBlendMode::Add,
            color_enabled: false,
            lscm_seam_angle_deg: 30.0,
            island_padding_mm: -1.0,
            lscm_seam_edges: Vec::new(),
            islands: Vec::new(),
            island_groups: Vec::new(),
            lscm_uv_overrides: Vec::new(),
        }
    }
}

impl TextureDisplacementLayer {
    pub fn empty(&self) -> bool {
        self.image_data
            .as_ref()
            .is_none_or(|image| image.bytes.is_empty())
    }

    fn decoded_texture(&self) -> Cow<'_, DecodedHeightTexture> {
        let Some(image) = self.image_data.as_ref() else {
            return Cow::Owned(DecodedHeightTexture::default());
        };
        let raw = image.decoded();
        if raw.empty() {
            return Cow::Borrowed(raw);
        }
        if !self.preview_adjust.identity() {
            let mut result = image::apply_texture_adjustments(raw, &self.preview_adjust);
            self.smooth_decoded(&mut result);
            return Cow::Owned(result);
        }
        if self.smoothing > 0.0 {
            let mut result = raw.clone();
            self.smooth_decoded(&mut result);
            return Cow::Owned(result);
        }
        Cow::Borrowed(raw)
    }

    fn decoded_raw_texture(&self) -> Cow<'_, DecodedHeightTexture> {
        let Some(image) = self.image_data.as_ref() else {
            return Cow::Owned(DecodedHeightTexture::default());
        };
        let raw = image.decoded();
        if raw.empty() || self.preview_adjust.identity() {
            return Cow::Borrowed(raw);
        }
        Cow::Owned(image::apply_texture_adjustments(raw, &self.preview_adjust))
    }

    fn smooth_decoded(&self, result: &mut DecodedHeightTexture) {
        if self.smoothing <= 0.0 {
            return;
        }
        let span = 0.05 * result.width.min(result.height) as f32;
        let radius = self.smoothing.clamp(0.0, 1.0) * span.min(48.0);
        image::smooth_height_pixels(&mut result.pixels, result.width, result.height, radius);
        if result.has_color() {
            image::smooth_color_channels(result, radius);
        }
    }
}

/// One layer picture's encoded bytes and its decode-once cache; clones share both.
#[derive(Debug)]
pub struct LayerImage {
    bytes: Vec<u8>,
    crc32: u32,
    decoded: OnceLock<DecodedHeightTexture>,
}

impl PartialEq for LayerImage {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl LayerImage {
    pub fn new(bytes: Vec<u8>) -> Arc<Self> {
        Arc::new(Self {
            crc32: crc32fast::hash(&bytes),
            bytes,
            decoded: OnceLock::new(),
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn crc32(&self) -> u32 {
        self.crc32
    }

    pub fn decoded(&self) -> &DecodedHeightTexture {
        self.decoded.get_or_init(|| decode_bytes(&self.bytes))
    }
}

#[derive(Clone, Debug, Default)]
pub struct DecodedHeightTexture {
    pub pixels: Vec<u8>,
    pub rgb: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

impl DecodedHeightTexture {
    pub fn empty(&self) -> bool {
        self.width <= 0 || self.height <= 0 || self.pixels.is_empty()
    }

    pub fn has_color(&self) -> bool {
        !self.empty() && self.rgb.len() == self.width as usize * self.height as usize * 3
    }
}

#[derive(Clone, Debug, Default)]
pub struct ImageGreyscale {
    pub cols: usize,
    pub rows: usize,
    pub buf: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct ImageColorscale {
    pub cols: usize,
    pub rows: usize,
    pub bytes_per_pixel: i32,
    pub buf: Vec<u8>,
}

pub fn is_png(bytes: &[u8]) -> bool {
    png::is_png(bytes)
}

pub fn is_decodable_8bit_png(bytes: &[u8]) -> bool {
    png::is_decodable_8bit_png(bytes)
}

pub fn decode_png(bytes: &[u8]) -> Option<ImageGreyscale> {
    png::decode_png(bytes)
}

pub fn decode_colored_png(bytes: &[u8]) -> Option<ImageColorscale> {
    png::decode_colored_png(bytes)
}

pub fn height_texture_has_color(layer: &TextureDisplacementLayer) -> bool {
    if layer.empty() {
        return false;
    }
    layer.decoded_raw_texture().has_color()
}

pub fn decode_height_texture(layer: &TextureDisplacementLayer) -> DecodedHeightTexture {
    layer.decoded_texture().into_owned()
}

pub(crate) fn decoded_raw_texture(
    layer: &TextureDisplacementLayer,
) -> Cow<'_, DecodedHeightTexture> {
    layer.decoded_raw_texture()
}

pub(crate) fn decoded_texture(layer: &TextureDisplacementLayer) -> Cow<'_, DecodedHeightTexture> {
    layer.decoded_texture()
}

fn decode_bytes(bytes: &[u8]) -> DecodedHeightTexture {
    let mut result = DecodedHeightTexture::default();
    if let Some(img) = decode_png(bytes) {
        if img.cols == 0 || img.rows == 0 {
            return result;
        }
        result.width = img.cols as i32;
        result.height = img.rows as i32;
        result.pixels = img.buf;
    } else if let Some(col) = decode_colored_png(bytes) {
        let bpp = col.bytes_per_pixel as usize;
        if col.cols == 0 || col.rows == 0 || col.bytes_per_pixel < 3 {
            return result;
        }
        if col.buf.len() != col.cols * col.rows * bpp {
            return result;
        }
        let w = col.cols;
        let h = col.rows;
        result.width = w as i32;
        result.height = h as i32;
        result.pixels = vec![0; w * h];
        result.rgb = vec![0; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let src = &col.buf[((h - 1 - y) * w + x) * bpp..];
                let (r, g, b) = (src[0], src[1], src[2]);
                let dst = y * w + x;
                result.rgb[dst * 3] = r;
                result.rgb[dst * 3 + 1] = g;
                result.rgb[dst * 3 + 2] = b;
                let luma = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
                result.pixels[dst] = luma.round() as u8;
            }
        }
    }
    result
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextureDetail {
    pub mean_gradient: f32,
    pub sharp_fraction: f32,
    pub pixels_per_edge: f32,
    pub flat_share: f32,
    pub flat_colors: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2Resolution {
    pub edge_mm: f32,
    pub budget_k: i32,
    pub texel_mm: f32,
    pub pixels_per_edge: f32,
    pub budget_bound: bool,
}
