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
/// Font name-table/OS-2 metadata written into `FontProp` like `WxFontUtils::update_property`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFaceMetadata {
    pub face_name: String,
    pub family: Option<String>,
    pub style: Option<String>,
    pub weight: Option<String>,
    pub bold: bool,
    pub italic: bool,
}

pub struct EmbossFont {
    data: Vec<u8>,
    infos: Vec<FontInfo>,
    metadata: Vec<FontFaceMetadata>,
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
        let mut metadata = Vec::with_capacity(count as usize);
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
            metadata.push(face_metadata(&face));
        }
        Ok(Self {
            data: data.to_vec(),
            infos,
            metadata,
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

    pub fn face_metadata(&self, collection: u32) -> Result<FontFaceMetadata, EmbossError> {
        self.metadata
            .get(collection as usize)
            .cloned()
            .ok_or_else(|| EmbossError::InvalidFont("font collection index out of range".into()))
    }

    /// Characters in `text` the face has no glyph for (`can_write`).
    pub fn missing_glyphs(&self, collection: u32, text: &str) -> Result<String, EmbossError> {
        let face = Face::parse(&self.data, collection)
            .map_err(|error| EmbossError::InvalidFont(format!("font parse failed: {error:?}")))?;
        Ok(text
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .filter(|ch| face.glyph_index(*ch).is_none_or(|glyph| glyph.0 == 0))
            .collect())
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

fn name_string(face: &Face<'_>, id: u16) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|name| name.name_id == id)
        .filter_map(|name| name.to_string())
        .find(|text| !text.trim().is_empty())
}

fn face_name(face: &Face<'_>) -> String {
    // `wxFont::GetFaceName()` is the family name written by the UI; the 3MF keeps it to
    // find a similar face on another machine.
    [16, 1, 4, 6]
        .into_iter()
        .find_map(|id| name_string(face, id))
        .unwrap_or_default()
}

fn weight_name(weight: u16) -> Option<&'static str> {
    match weight {
        0..=149 => Some("thin"),
        150..=249 => Some("extraLight"),
        250..=349 => Some("light"),
        350..=449 => None,
        450..=549 => Some("medium"),
        550..=649 => Some("semibold"),
        650..=749 => Some("bold"),
        750..=849 => Some("extraBold"),
        850..=949 => Some("heavy"),
        _ => Some("extraHeavy"),
    }
}

fn face_metadata(face: &Face<'_>) -> FontFaceMetadata {
    let style = if face.is_italic() {
        Some(
            if face.style() == ttf_parser::Style::Oblique {
                "slant"
            } else {
                "italic"
            }
            .to_owned(),
        )
    } else {
        None
    };
    let weight = face.weight().to_number();
    FontFaceMetadata {
        face_name: face_name(face),
        family: Some(
            if face.is_monospaced() {
                "teletype"
            } else {
                "swiss"
            }
            .to_owned(),
        ),
        style,
        weight: weight_name(weight).map(str::to_owned),
        bold: weight >= 600 || face.is_bold(),
        italic: face.is_italic(),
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
