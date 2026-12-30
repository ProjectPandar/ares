//! SVG emboss shapes (`libslic3r/NSVGUtils.cpp`, `deps_src/nanosvg/nanosvg.h`).
//!
//! The parser keeps nanosvg's lenient XML/attribute rules, units and viewBox scaling.
//! Geometry follows `NSVGUtils.cpp`: `create_shape_with_ids`, warnings from
//! `GLGizmoSVG.cpp:1132-1205`, then the same `polygons2model` as text.

mod flatten;
mod gradient;
mod parse;
mod path;
mod path_commands;
mod shapes;
mod style;
mod transform;
mod warnings;
mod xml;

pub use flatten::create_shape_with_ids;
pub use parse::parse_svg;
pub use style::{SvgFillRule, SvgLineCap, SvgLineJoin, SvgPaint, SvgPaintType};

use super::{
    EmbossError, EmbossMesh, EmbossTextShape, TextGlyphShape, TextMeshOptions, heal, mesh,
};
use crate::geometry::{BoundingBox, Point};

/// `SCALING_FACTOR_INTERNAL` (`libslic3r.h:65`): SVG lattice units per millimetre.
pub const SVG_SCALE: f64 = 0.000_001;

/// `NSVGLineParams` (`NSVGUtils.hpp:21-42`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgLineParams {
    pub tesselation_tolerance: f64,
    pub max_level: i32,
    pub scale: f64,
    pub is_y_negative: bool,
    pub arc_tolerance: f64,
    pub max_heal_iteration: u32,
}

impl SvgLineParams {
    pub fn new(tesselation_tolerance: f64) -> Self {
        Self {
            tesselation_tolerance,
            max_level: 10,
            scale: 1.0 / SVG_SCALE,
            is_y_negative: true,
            arc_tolerance: tesselation_tolerance.powf(1.0 / 3.0),
            max_heal_iteration: 10,
        }
    }
}

/// `get_tesselation_tolerance` (`GLGizmoSVG.cpp:125-129`).
pub fn get_tessellation_tolerance(scale: f64) -> f64 {
    let tolerance_mm = 0.1_f64;
    tolerance_mm * tolerance_mm / SVG_SCALE / SVG_SCALE / scale / scale
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgPath {
    /// Cubic segments: `x0,y0, [cp1x,cp1y,cp2x,cp2y,x1,y1], ...`.
    pub pts: Vec<[f32; 2]>,
    pub closed: bool,
    pub bounds: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgShape {
    pub id: String,
    pub fill: SvgPaint,
    pub stroke: SvgPaint,
    pub opacity: f32,
    pub stroke_width: f32,
    pub stroke_dash_offset: f32,
    pub stroke_dash_array: Vec<f32>,
    pub stroke_line_join: SvgLineJoin,
    pub stroke_line_cap: SvgLineCap,
    pub miter_limit: f32,
    pub fill_rule: SvgFillRule,
    pub visible: bool,
    pub bounds: [f32; 4],
    pub fill_gradient: String,
    pub stroke_gradient: String,
    pub paths: Vec<SvgPath>,
}

/// Parsed `NSVGimage`; coordinates and stroke widths are in millimetres (`units = "mm"`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SvgImage {
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<SvgShape>,
}

/// Result of `create_shape_with_ids` plus the image needed by `create_shape_warnings`.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbossSvgShape {
    pub shapes_with_ids: Vec<TextGlyphShape>,
    pub final_expolygons: Vec<crate::geometry::ExPolygon>,
    pub is_healed: bool,
    pub scale: f64,
    pub image: SvgImage,
}

fn center_shapes(shapes: &mut [TextGlyphShape]) {
    let mut bounds: Option<BoundingBox> = None;
    for shape in shapes.iter() {
        for expolygon in &shape.expolygons {
            for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
                for point in polygon.points() {
                    let point = *point;
                    bounds = Some(match bounds {
                        None => BoundingBox::new(point, point),
                        Some(current) => BoundingBox::new(
                            Point::new(
                                current.min().x().min(point.x()),
                                current.min().y().min(point.y()),
                            ),
                            Point::new(
                                current.max().x().max(point.x()),
                                current.max().y().max(point.y()),
                            ),
                        ),
                    });
                }
            }
        }
    }
    let Some(bounds) = bounds else {
        return;
    };
    let center = bounds.center();
    let shift = Point::new(-center.x(), -center.y());
    for shape in shapes {
        for expolygon in &mut shape.expolygons {
            super::shape::translate_expolygons(
                std::slice::from_mut(expolygon),
                (shift.x(), shift.y()),
            );
        }
    }
}

/// `create_shape_with_ids` (`NSVGUtils.cpp:38-74`): visible fill/stroke shapes, centered.
pub fn svg_shapes(
    image: &SvgImage,
    params: &SvgLineParams,
) -> Result<Vec<TextGlyphShape>, EmbossError> {
    let mut shapes = create_shape_with_ids(image, params)?;
    center_shapes(&mut shapes);
    Ok(shapes)
}

/// Parses and shapes SVG bytes with `get_tessellation_tolerance(scale)`.
pub fn svg_shape(data: &str, scale: f64) -> Result<EmbossSvgShape, EmbossError> {
    let image = parse_svg(data);
    let params = SvgLineParams::new(get_tessellation_tolerance(scale));
    let shapes_with_ids = svg_shapes(&image, &params)?;
    let internal: Vec<super::shape::ExPolygonsWithId> = shapes_with_ids
        .iter()
        .map(|shape| super::shape::ExPolygonsWithId {
            id: shape.id,
            expoly: shape.expolygons.clone(),
            is_healed: shape.is_healed,
        })
        .collect();
    let final_shape = heal::union_with_delta(&internal, 50.0, 10)?;
    Ok(EmbossSvgShape {
        shapes_with_ids,
        final_expolygons: final_shape.expolygons,
        is_healed: final_shape.is_healed,
        scale: SVG_SCALE,
        image,
    })
}

/// `create_shape_warnings` (`GLGizmoSVG.cpp:1132-1205`).
pub fn create_shape_warnings(shape: &EmbossSvgShape, scale: f32) -> Vec<String> {
    warnings::create_shape_warnings(shape, scale)
}

/// Extrudes the SVG with the same `Emboss::polygons2model` as text.
pub fn svg_to_mesh(
    shape: &EmbossSvgShape,
    options: &TextMeshOptions,
) -> Result<EmbossMesh, EmbossError> {
    let text_shape = EmbossTextShape {
        scale: shape.scale,
        glyphs: shape.shapes_with_ids.clone(),
        final_expolygons: shape.final_expolygons.clone(),
        is_healed: shape.is_healed,
    };
    mesh::orthographic_mesh(&text_shape, options)
}
