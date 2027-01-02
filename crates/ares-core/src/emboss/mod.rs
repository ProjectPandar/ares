//! Text emboss shape generation (`libslic3r/Emboss.cpp` at v2.5.5 `3c88cf76`) and
//! orthographic extrusion (`Emboss::polygons2model`, `src/slic3r/GUI/Jobs/EmbossJob.cpp:958-980`).
//! Slice A covers font outlines, line layout/alignment, healing and flat orthographic meshes.

mod font;
mod heal;
mod mesh;
mod per_glyph;
mod shape;
pub mod svg;

pub use crate::geometry::{ExPolygon, Point, Polygon};

pub use font::{EmbossFont, FontFaceMetadata};
pub use mesh::EmbossMesh;
pub use per_glyph::{SurfacePart, per_glyph_mesh};

/// Errors while loading a font or producing an embossed shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmbossError {
    InvalidFont(String),
    InvalidInput(String),
}

/// Horizontal text alignment (`FontProp::HorizontalAlign`, `TextConfiguration.hpp:50-54`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorizontalAlign {
    Left,
    Center,
    Right,
}

/// Vertical text alignment (`FontProp::VerticalAlign`, `TextConfiguration.hpp:50-54`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalAlign {
    Top,
    Center,
    Bottom,
}

/// Text shape fields from `FontProp`, `TextConfiguration.hpp:21-110`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextShapeOptions {
    pub height: f32,
    pub char_gap: Option<i32>,
    pub line_gap: Option<i32>,
    pub boldness: Option<f32>,
    pub skew: Option<f32>,
    pub collection: u32,
    pub horizontal: HorizontalAlign,
    pub vertical: VerticalAlign,
}

impl Default for TextShapeOptions {
    fn default() -> Self {
        Self {
            height: 10.0,
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            collection: 0,
            horizontal: HorizontalAlign::Center,
            vertical: VerticalAlign::Center,
        }
    }
}

/// Orthographic mesh fields from `EmbossProjection` and the create-volume job
/// (`EmbossJob.cpp:958-980`): depth, outside/inside side and `from_surface` offset.
#[derive(Clone, Debug, PartialEq)]
pub struct TextMeshOptions {
    pub shape: TextShapeOptions,
    pub depth: f64,
    pub is_outside: bool,
    pub from_surface: Option<f32>,
}

impl Default for TextMeshOptions {
    fn default() -> Self {
        Self {
            shape: TextShapeOptions::default(),
            depth: 1.0,
            is_outside: true,
            from_surface: None,
        }
    }
}

/// One glyph's 2D polygons (`ExPolygonsWithId`, `EmbossShape.hpp:38-55`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextGlyphShape {
    pub id: u32,
    pub is_healed: bool,
    pub expolygons: Vec<ExPolygon>,
}

/// Text shape before and after `union_with_delta(UNION_DELTA, 10)`.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbossTextShape {
    pub scale: f64,
    pub glyphs: Vec<TextGlyphShape>,
    pub final_expolygons: Vec<ExPolygon>,
    pub is_healed: bool,
}

/// Converts `text` with the loaded `font` into per-glyph shapes and the final union
/// (`Emboss::text2vshapes`, `union_with_delta`; `Emboss.cpp:1340-1465`).
pub fn text_shape(
    text: &str,
    font: &mut EmbossFont,
    options: &TextShapeOptions,
) -> Result<EmbossTextShape, EmbossError> {
    shape::text_shape(text, font, options)
}

/// Converts `text` into the flat orthographic mesh `Emboss::polygons2model` returns
/// for `create_mesh` (`EmbossJob.cpp:958-980`).
pub fn text_to_mesh(
    text: &str,
    font: &mut EmbossFont,
    options: &TextMeshOptions,
) -> Result<EmbossMesh, EmbossError> {
    let shape = text_shape(text, font, &options.shape)?;
    shape_to_mesh(&shape, options)
}

/// Extrudes an already shaped text with `Emboss::polygons2model`.
pub fn shape_to_mesh(
    shape: &EmbossTextShape,
    options: &TextMeshOptions,
) -> Result<EmbossMesh, EmbossError> {
    mesh::orthographic_mesh(shape, options)
}
