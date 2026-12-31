//! `libslic3r/TextureDisplacement` slice 3: height image decode, sampling, projections, blending.

mod detail;
mod image;
mod png;
mod sampling;

pub use detail::{analyze_texture_detail, recommend_v2_resolution};
pub use sampling::{
    LayerPoint, TexelTap, UvTransform, apply_uv_transform, blend_displacement, box_projection_axes,
    project_cylindrical, project_planar, project_spherical, project_uv_projective,
    sample_layer_color, sample_layer_height, triplanar_weights,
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
    ModelUv,
    ViewProjected,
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

#[derive(Clone, Debug)]
pub struct TextureDisplacementLayer {
    pub slot: i32,
    pub image_data: Option<Vec<u8>>,
    pub depth_mm: f32,
    pub tiling_scale: f32,
    pub rotation_deg: f32,
    pub offset: [f32; 2],
    pub invert: bool,
    pub midlevel: f32,
    pub smoothing: f32,
    pub tile_enabled: bool,
    pub tile_method: TextureTileMethod,
    pub projection_method: TextureProjectionMethod,
    pub view_project_right: [f32; 3],
    pub view_project_up: [f32; 3],
    pub view_project_projective: bool,
    pub view_project_matrix: [f32; 12],
    pub preview_adjust: TextureAdjustments,
    pub blend_mode: TextureBlendMode,
    pub color_enabled: bool,
}

impl Default for TextureDisplacementLayer {
    fn default() -> Self {
        Self {
            slot: -1,
            image_data: None,
            depth_mm: 0.4,
            tiling_scale: 12.5,
            rotation_deg: 0.0,
            offset: [0.0, 0.0],
            invert: false,
            midlevel: 0.0,
            smoothing: 0.0,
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
        }
    }
}

impl TextureDisplacementLayer {
    pub fn empty(&self) -> bool {
        self.image_data.as_ref().is_none_or(Vec::is_empty)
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
    decode_height_texture(layer).has_color()
}

pub fn decode_height_texture(layer: &TextureDisplacementLayer) -> DecodedHeightTexture {
    let mut result = DecodedHeightTexture::default();
    let Some(bytes) = layer.image_data.as_deref() else {
        return result;
    };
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
    } else {
        return result;
    }
    if !layer.preview_adjust.identity() {
        result = image::apply_texture_adjustments(&result, &layer.preview_adjust);
    }
    if layer.smoothing > 0.0 {
        let span = 0.05 * result.width.min(result.height) as f32;
        let radius = layer.smoothing.clamp(0.0, 1.0) * span.min(48.0);
        image::smooth_height_pixels(&mut result.pixels, result.width, result.height, radius);
        if result.has_color() {
            image::smooth_color_channels(&mut result, radius);
        }
    }
    result
}

#[derive(Clone, Copy, Debug)]
pub struct Transform3d {
    pub matrix: [[f64; 4]; 4],
}

impl Default for Transform3d {
    fn default() -> Self {
        Self::identity()
    }
}

impl Transform3d {
    pub fn identity() -> Self {
        Self {
            matrix: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn apply_point(&self, point: [f64; 3]) -> [f64; 3] {
        let m = &self.matrix;
        [
            m[0][0] * point[0] + m[0][1] * point[1] + m[0][2] * point[2] + m[0][3],
            m[1][0] * point[0] + m[1][1] * point[1] + m[1][2] * point[2] + m[1][3],
            m[2][0] * point[0] + m[2][1] * point[1] + m[2][2] * point[2] + m[2][3],
        ]
    }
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
