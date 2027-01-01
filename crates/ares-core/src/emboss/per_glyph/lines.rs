use crate::geometry::{BoundingBox, CoordinateScale, ExPolygon, FillRule, union_ex};
use crate::mesh_slicer::slice_mesh_ex;
use crate::{CancelToken, Transform3d};

use super::super::shape::SHAPE_SCALE;
use super::super::{
    EmbossError, EmbossFont, EmbossTextShape, TextGlyphShape, TextMeshOptions, VerticalAlign,
};
use super::SurfacePart;
use super::sample::{TextLine, select_closest_contour};

const ASCENT_CENTER: f64 = 1.0 / 3.0;

fn line_height(
    info: crate::emboss::font::FontInfo,
    options: &super::super::TextShapeOptions,
) -> i64 {
    let line = info.ascent - info.descent + info.linegap + options.line_gap.unwrap_or(0);
    (line as f64 / SHAPE_SCALE) as i64
}

fn align_y_offset(
    align: VerticalAlign,
    count_lines: usize,
    info: crate::emboss::font::FontInfo,
    options: &super::super::TextShapeOptions,
) -> f64 {
    let line_height = line_height(info, options);
    let ascent = (info.ascent as f64 / SHAPE_SCALE) as i64;
    let line_center = (ascent as f64 * ASCENT_CENTER).round() as i64;
    let offset = match align {
        VerticalAlign::Bottom => (line_height * (count_lines as i64 - 1)) as f32,
        VerticalAlign::Top => -ascent as f32,
        VerticalAlign::Center => {
            (-(line_center as f64) + (line_height * (count_lines as i64 - 1)) as f64 / 2.0) as f32
        }
    };
    f64::from(offset)
}

pub(super) fn create_line_bounds(
    shapes: &[TextGlyphShape],
    count_lines: usize,
) -> Vec<Vec<Option<BoundingBox>>> {
    let mut result = vec![Vec::new(); count_lines];
    let mut line_index = 0usize;
    for shape in shapes {
        let bounds = BoundingBox::from_expolygons(&shape.expolygons);
        result[line_index].push(bounds);
        if shape.id == u32::from('\n') {
            line_index += 1;
        }
    }
    result
}

fn rotation_x_minus_90() -> Transform3d {
    Transform3d::from_rows([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

pub(super) fn text_lines(
    parts: &[SurfacePart],
    text_transform: Transform3d,
    line_centers: &[f32],
) -> Result<Vec<TextLine>, EmbossError> {
    let cancel = CancelToken::new();
    let c_trafo = text_transform.then(rotation_x_minus_90());
    let c_trafo_inv = c_trafo
        .try_inverse_affine()
        .ok_or_else(|| EmbossError::InvalidInput("text transform is not invertible".into()))?;
    let slice = |plane: f32| -> Result<Vec<ExPolygon>, EmbossError> {
        let mut polygons = Vec::new();
        for part in parts {
            if part.triangles.is_empty() {
                continue;
            }
            let transform = c_trafo_inv.then(part.transform);
            let layers = slice_mesh_ex(
                (&part.vertices, &part.triangles),
                &[plane],
                (transform, CoordinateScale::Normal),
                &cancel,
            )
            .map_err(|error| {
                EmbossError::InvalidInput(format!("mesh slicing failed: {error:?}"))
            })?;
            for expolygon in layers.into_iter().next().unwrap_or_default() {
                polygons.push(expolygon.contour().clone());
                polygons.extend(expolygon.holes().iter().cloned());
            }
        }
        if polygons.is_empty() {
            return Ok(Vec::new());
        }
        union_ex(&polygons, FillRule::NonZero)
            .map_err(|error| EmbossError::InvalidInput(format!("contour union failed: {error:?}")))
    };
    let mut line_contours = Vec::with_capacity(line_centers.len());
    for &plane in line_centers {
        let mut contours = slice(plane)?;
        if contours.is_empty() {
            contours = slice(0.0)?;
        }
        line_contours.push(contours);
    }
    let mut lines = select_closest_contour(&line_contours)?;
    for (line, &y) in lines.iter_mut().zip(line_centers) {
        line.y = y;
    }
    Ok(lines)
}

pub(super) fn line_centers(
    text: &str,
    font: &mut EmbossFont,
    options: &TextMeshOptions,
    shape: &EmbossTextShape,
) -> Result<Vec<f32>, EmbossError> {
    let info = font.info(options.shape.collection)?;
    let count_lines = text.chars().filter(|&ch| ch == '\n').count() + 1;
    let line_height_mm = line_height(info, &options.shape) as f64 * shape.scale;
    let first_line_center = f64::from(options.shape.height) * ASCENT_CENTER
        + align_y_offset(options.shape.vertical, count_lines, info, &options.shape) * shape.scale;
    Ok((0..count_lines)
        .map(|index| (first_line_center - index as f64 * line_height_mm) as f32)
        .collect())
}
