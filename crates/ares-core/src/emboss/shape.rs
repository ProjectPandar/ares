//! Text layout and alignment (`Emboss.cpp:1288-1470,2041-2120`).

use super::font::{self, CachedGlyph, EmbossFont, GlyphCache};
use super::heal;
use super::{
    EmbossError, EmbossTextShape, HorizontalAlign, TextGlyphShape, TextShapeOptions, VerticalAlign,
};
use crate::geometry::{ExPolygon, JoinType, Point, Polygon, offset_expolygons, union_ex};
use ttf_parser::Face;

pub(super) const SHAPE_SCALE: f64 = 0.001;
const ASCENT_CENTER: f64 = 1.0 / 3.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExPolygonsWithId {
    pub(crate) id: u32,
    pub(crate) expoly: Vec<ExPolygon>,
    pub(crate) is_healed: bool,
}

fn line_height(info: font::FontInfo, options: &TextShapeOptions) -> i64 {
    let line = info.ascent - info.descent + info.linegap + options.line_gap.unwrap_or(0);
    (line as f64 / SHAPE_SCALE) as i64
}

pub(crate) fn translate_expolygons(shape: &mut [ExPolygon], offset: (i64, i64)) {
    let translate = |polygon: &Polygon| {
        Polygon::new(
            polygon
                .points()
                .iter()
                .map(|point| Point::new(point.x() + offset.0, point.y() + offset.1))
                .collect(),
        )
    };
    for expolygon in shape {
        let contour = translate(expolygon.contour());
        let holes = expolygon.holes().iter().map(translate).collect();
        *expolygon = ExPolygon::new(contour, holes);
    }
}

fn apply_glyph_props(
    mut shape: Vec<ExPolygon>,
    options: &TextShapeOptions,
) -> Result<Vec<ExPolygon>, EmbossError> {
    if shape.is_empty() {
        return Ok(shape);
    }
    if let Some(boldness) = options.boldness {
        let delta = boldness / SHAPE_SCALE as f32 / options.height;
        let offset = offset_expolygons(&shape, delta, JoinType::Miter, 3.0).map_err(|error| {
            EmbossError::InvalidInput(format!("glyph boldness offset failed: {error:?}"))
        })?;
        let paths: Vec<Polygon> = offset
            .iter()
            .flat_map(|expolygon| {
                std::iter::once(expolygon.contour().clone())
                    .chain(expolygon.holes().iter().cloned())
            })
            .collect();
        shape = union_ex(&paths, crate::geometry::FillRule::NonZero).map_err(|error| {
            EmbossError::InvalidInput(format!("glyph boldness union failed: {error:?}"))
        })?;
    }
    if let Some(ratio) = options.skew {
        let skew = |polygon: &Polygon| {
            Polygon::new(
                polygon
                    .points()
                    .iter()
                    .map(|point| {
                        Point::new(
                            point.x() + (point.y() as f64 * f64::from(ratio)).round() as i64,
                            point.y(),
                        )
                    })
                    .collect(),
            )
        };
        for expolygon in &mut shape {
            let contour = skew(expolygon.contour());
            let holes = expolygon.holes().iter().map(skew).collect();
            *expolygon = ExPolygon::new(contour, holes);
        }
    }
    Ok(shape)
}

type Extents = Option<(i64, i64, i64, i64)>;

fn extents(shape: &[ExPolygon]) -> Extents {
    let mut min_x = i64::MAX;
    let mut min_y = i64::MAX;
    let mut max_x = i64::MIN;
    let mut max_y = i64::MIN;
    let mut any = false;
    for expolygon in shape {
        for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
            for point in polygon.points() {
                any = true;
                min_x = min_x.min(point.x());
                min_y = min_y.min(point.y());
                max_x = max_x.max(point.x());
                max_y = max_y.max(point.y());
            }
        }
    }
    any.then_some((min_x, min_y, max_x, max_y))
}

fn merge(a: Extents, b: Extents) -> Extents {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
        (a, None) => a,
        (None, b) => b,
    }
}

fn align_shape(
    shapes: &mut [ExPolygonsWithId],
    text: &str,
    options: &TextShapeOptions,
    info: font::FontInfo,
) {
    let chars: Vec<char> = text.chars().collect();
    let count_lines = chars.iter().filter(|&&ch| ch == '\n').count() as i64 + 1;
    let ascent = (info.ascent as f64 / SHAPE_SCALE) as i64;
    let height = line_height(info, options);
    let line_center = (ascent as f64 * ASCENT_CENTER).round() as i64;
    let y_offset = match options.vertical {
        VerticalAlign::Bottom => height * (count_lines - 1),
        VerticalAlign::Top => -ascent,
        VerticalAlign::Center => {
            (-(line_center as f64) + (height * (count_lines - 1)) as f64 / 2.0) as i64
        }
    };
    if options.horizontal == HorizontalAlign::Left {
        for shape in shapes {
            translate_expolygons(&mut shape.expoly, (0, y_offset));
        }
        return;
    }
    let shape_bb = shapes
        .iter()
        .fold(None, |bb, shape| merge(bb, extents(&shape.expoly)));
    let Some(shape_bb) = shape_bb else {
        return;
    };
    let line_bb = |start: usize| {
        let mut bb = None;
        for (index, shape) in shapes.iter().enumerate().skip(start) {
            if chars.get(index) == Some(&'\n') {
                break;
            }
            bb = merge(bb, extents(&shape.expoly));
        }
        bb
    };
    let x_offset = |line: Extents| {
        let Some((min_x, _, max_x, _)) = line else {
            return 0;
        };
        let width = shape_bb.2 - shape_bb.0;
        let line_width = max_x - min_x;
        match options.horizontal {
            HorizontalAlign::Right => -shape_bb.2 + (width - line_width),
            HorizontalAlign::Center => -((shape_bb.0 + shape_bb.2) / 2) + (width - line_width) / 2,
            HorizontalAlign::Left => 0,
        }
    };
    let mut line_offsets = Vec::with_capacity(shapes.len());
    let mut current_x = x_offset(line_bb(0));
    for (index, ch) in chars.iter().enumerate() {
        line_offsets.push(current_x);
        if *ch == '\n' {
            current_x = x_offset(line_bb(index + 1));
        }
    }
    for (index, shape) in shapes.iter_mut().enumerate() {
        if chars.get(index) == Some(&'\n') {
            continue;
        }
        translate_expolygons(&mut shape.expoly, (line_offsets[index], y_offset));
    }
}

struct GlyphBuilder<'a, 'face> {
    face: &'a Face<'face>,
    cache: &'a mut GlyphCache,
    info: font::FontInfo,
    options: &'a TextShapeOptions,
}

impl GlyphBuilder<'_, '_> {
    fn glyph(&mut self, ch: char) -> Result<Option<(Vec<ExPolygon>, i64)>, EmbossError> {
        if let Some(cached) = self.cache.get(&ch) {
            return Ok(Some((cached.shape.clone(), cached.advance)));
        }
        let flatness = font::flatness_for(self.info, self.options.height);
        let Some(glyph) = font::glyph_from_face(self.face, ch, flatness)? else {
            return Ok(None);
        };
        let advance = glyph.advance_width + self.options.char_gap.unwrap_or(0);
        let advance = ((advance as f64 / SHAPE_SCALE) as i32) as i64;
        let shape = apply_glyph_props(glyph.shape, self.options)?;
        self.cache.insert(
            ch,
            CachedGlyph {
                shape: shape.clone(),
                advance,
            },
        );
        Ok(Some((shape, advance)))
    }

    fn line_height(&self) -> i64 {
        line_height(self.info, self.options)
    }

    fn letter2shapes(
        &mut self,
        ch: char,
        cursor: &mut (i64, i64),
    ) -> Result<Vec<ExPolygon>, EmbossError> {
        if ch == '\n' {
            cursor.0 = 0;
            cursor.1 -= self.line_height();
            return Ok(Vec::new());
        }
        if ch == '\t' {
            if let Some((_, advance)) = self.glyph(' ')? {
                cursor.0 += 4 * advance;
            }
            return Ok(Vec::new());
        }
        if ch == '\r' {
            return Ok(Vec::new());
        }
        let Some((expolygons, advance)) = self.glyph(ch)? else {
            return Ok(Vec::new());
        };
        let mut shifted = expolygons;
        translate_expolygons(&mut shifted, *cursor);
        cursor.0 += advance;
        Ok(shifted)
    }
}

pub(crate) fn text_shape(
    text: &str,
    font: &mut EmbossFont,
    options: &TextShapeOptions,
) -> Result<EmbossTextShape, EmbossError> {
    if options.height <= 0.0 {
        return Err(EmbossError::InvalidInput(
            "text height must be positive".into(),
        ));
    }
    let info = font.info(options.collection)?;
    if info.unit_per_em <= 0 {
        return Err(EmbossError::InvalidFont("invalid units_per_em".into()));
    }
    font.with_face(options, |face, cache| {
        let mut builder = GlyphBuilder {
            face,
            cache,
            info,
            options,
        };
        let mut cursor = (0i64, 0i64);
        let mut shapes = Vec::new();
        for ch in text.chars() {
            let expoly = builder.letter2shapes(ch, &mut cursor)?;
            shapes.push(ExPolygonsWithId {
                id: ch as u32,
                expoly,
                is_healed: true,
            });
        }
        align_shape(&mut shapes, text, options, info);
        let final_shape = heal::union_with_delta(&shapes, 50.0, 10)?;
        let scale = f64::from(options.height) / f64::from(info.unit_per_em) * SHAPE_SCALE;
        Ok(EmbossTextShape {
            glyphs: shapes
                .into_iter()
                .map(|shape| TextGlyphShape {
                    id: shape.id,
                    is_healed: shape.is_healed,
                    expolygons: shape.expoly,
                })
                .collect(),
            final_expolygons: final_shape.expolygons,
            is_healed: final_shape.is_healed,
            scale,
        })
    })
}
