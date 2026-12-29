//! Loaded font file, face metrics and glyph cache (`Emboss.cpp:284-306,
//! 779-910, 1132-1194`). `ttf-parser` supplies the table parser; vertex order,
//! flattening and healing follow stb_truetype and `heal_polygons`.

use std::collections::BTreeMap;

use ttf_parser::Face;

use super::heal;
use super::{EmbossError, TextShapeOptions};
use crate::geometry::{ExPolygon, FillRule, Point, Polygon};

mod outline;

const SHAPE_SCALE: f64 = 0.001;
const RESOLUTION: f32 = 0.0125;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FontInfo {
    pub(crate) ascent: i32,
    pub(crate) descent: i32,
    pub(crate) linegap: i32,
    pub(crate) unit_per_em: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GlyphCacheKey {
    height: u32,
    char_gap: Option<i32>,
    line_gap: Option<i32>,
    boldness: Option<u32>,
    skew: Option<u32>,
    collection: u32,
}

impl GlyphCacheKey {
    fn new(options: &TextShapeOptions) -> Self {
        Self {
            height: options.height.to_bits(),
            char_gap: options.char_gap,
            line_gap: options.line_gap,
            boldness: options.boldness.map(f32::to_bits),
            skew: options.skew.map(f32::to_bits),
            collection: options.collection,
        }
    }
}

pub(crate) struct CachedGlyph {
    pub(crate) shape: Vec<ExPolygon>,
    pub(crate) advance: i64,
}

pub(crate) type GlyphCache = BTreeMap<char, CachedGlyph>;

/// Font bytes, face metrics and the glyph cache from `FontFileWithCache`
/// (`Emboss.hpp:53-129`, `EmbossStyleManager.cpp:328-333`). Load once and pass
/// it to `text_shape` / `text_to_mesh`; the cache is reused until height,
/// gap, boldness, skew or collection changes.
pub struct EmbossFont {
    data: Vec<u8>,
    infos: Vec<FontInfo>,
    cache: GlyphCache,
    cache_key: Option<GlyphCacheKey>,
}

impl EmbossFont {
    /// Copies the font bytes once into the loaded font object.
    pub fn load(data: &[u8]) -> Result<Self, EmbossError> {
        if data.is_empty() {
            return Err(EmbossError::InvalidFont("font file is empty".into()));
        }
        let count = ttf_parser::fonts_in_collection(data).unwrap_or(1).max(1);
        let mut infos = Vec::with_capacity(count as usize);
        for index in 0..count {
            let face = Face::parse(data, index).map_err(|error| {
                EmbossError::InvalidFont(format!("font parse failed: {error:?}"))
            })?;
            infos.push(FontInfo {
                ascent: i32::from(face.ascender()),
                descent: i32::from(face.descender()),
                linegap: i32::from(face.line_gap()),
                unit_per_em: i32::from(face.units_per_em()),
            });
        }
        Ok(Self {
            data: data.to_vec(),
            infos,
            cache: GlyphCache::new(),
            cache_key: None,
        })
    }

    pub fn collection_count(&self) -> usize {
        self.infos.len()
    }

    pub fn cached_glyph_count(&self) -> usize {
        self.cache.len()
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.cache_key = None;
    }

    pub(crate) fn info(&self, collection: u32) -> Result<FontInfo, EmbossError> {
        self.infos
            .get(collection as usize)
            .copied()
            .ok_or_else(|| EmbossError::InvalidFont("font collection index out of range".into()))
    }

    pub(crate) fn with_face<T>(
        &mut self,
        options: &TextShapeOptions,
        run: impl FnOnce(&Face<'_>, &mut GlyphCache) -> Result<T, EmbossError>,
    ) -> Result<T, EmbossError> {
        let key = GlyphCacheKey::new(options);
        if self.cache_key != Some(key) {
            self.cache.clear();
            self.cache_key = Some(key);
        }
        let face = Face::parse(&self.data, options.collection)
            .map_err(|error| EmbossError::InvalidFont(format!("font parse failed: {error:?}")))?;
        run(&face, &mut self.cache)
    }
}

pub(crate) struct ParsedGlyph {
    pub(crate) shape: Vec<ExPolygon>,
    pub(crate) advance_width: i32,
}

pub(crate) fn glyph_from_face(
    face: &Face<'_>,
    ch: char,
    flatness: f32,
) -> Result<Option<ParsedGlyph>, EmbossError> {
    let Some(glyph_id) = face.glyph_index(ch) else {
        return Ok(None);
    };
    if glyph_id.0 == 0 {
        return Ok(None);
    }
    let advance_width = i32::from(face.glyph_hor_advance(glyph_id).unwrap_or(0));
    let contours = outline::glyph_contours(face, glyph_id, flatness);
    if contours.is_empty() {
        return Ok(Some(ParsedGlyph {
            shape: Vec::new(),
            advance_width,
        }));
    }
    let shape = contours_to_expolygons(contours)?;
    Ok(Some(ParsedGlyph {
        shape,
        advance_width,
    }))
}

fn to_point(point: (f32, f32)) -> Point {
    Point::new(
        (f64::from(point.0) / SHAPE_SCALE).round() as i64,
        (f64::from(point.1) / SHAPE_SCALE).round() as i64,
    )
}

fn contours_to_expolygons(contours: Vec<Vec<(f32, f32)>>) -> Result<Vec<ExPolygon>, EmbossError> {
    let mut polygons: Vec<Polygon> = Vec::new();
    for contour in contours {
        if contour.len() < 4 {
            continue;
        }
        let first = to_point(contour[0]);
        let last = to_point(*contour.last().unwrap());
        if first != last {
            continue;
        }
        let mut points: Vec<Point> = contour[..contour.len() - 1]
            .iter()
            .map(|&p| to_point(p))
            .collect();
        points.reverse();
        if points.len() >= 3 {
            polygons.push(Polygon::new(points));
        }
    }
    Ok(heal::heal_polygons(&polygons, FillRule::NonZero, 10)?.expolygons)
}

pub(crate) fn flatness_for(info: FontInfo, height: f32) -> f32 {
    (info.ascent as f32 * RESOLUTION / height).max(RESOLUTION)
}
