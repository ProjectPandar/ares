//! TrueType font file inspection and glyph outline conversion (`Emboss.cpp:284-306,
//! 779-910, 1132-1194`). `ttf-parser` supplies the table/cmap parser; vertex order and
//! flattening follow stb_truetype's `stbtt_GetGlyphShape` / `stbtt_FlattenCurves`.

use ttf_parser::{Face, OutlineBuilder, Tag};

use super::EmbossError;
use crate::geometry::{ExPolygon, Point, Polygon};

const SHAPE_SCALE: f64 = 0.001;
const RESOLUTION: f32 = 0.0125;

#[derive(Clone, Copy)]
pub(crate) struct FontInfo {
    pub(crate) ascent: i32,
    pub(crate) descent: i32,
    pub(crate) linegap: i32,
    pub(crate) unit_per_em: i32,
}

pub(crate) struct FontFile {
    data: Vec<u8>,
    infos: Vec<FontInfo>,
}

impl FontFile {
    pub(crate) fn load(data: Vec<u8>) -> Result<Self, EmbossError> {
        if data.is_empty() {
            return Err(EmbossError::InvalidFont("font file is empty".into()));
        }
        let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1).max(1);
        let mut infos = Vec::with_capacity(count as usize);
        for index in 0..count {
            let face = Face::parse(&data, index).map_err(|error| {
                EmbossError::InvalidFont(format!("font parse failed: {error:?}"))
            })?;
            infos.push(FontInfo {
                ascent: i32::from(face.ascender()),
                descent: i32::from(face.descender()),
                linegap: i32::from(face.line_gap()),
                unit_per_em: i32::from(face.units_per_em()),
            });
        }
        Ok(Self { data, infos })
    }

    pub(crate) fn info(&self, collection: u32) -> Result<FontInfo, EmbossError> {
        self.infos
            .get(collection as usize)
            .copied()
            .ok_or_else(|| EmbossError::InvalidFont("font collection index out of range".into()))
    }

    pub(crate) fn glyph(
        &self,
        ch: char,
        collection: u32,
        flatness: f32,
    ) -> Result<Option<ParsedGlyph>, EmbossError> {
        let face = Face::parse(&self.data, collection)
            .map_err(|error| EmbossError::InvalidFont(format!("font parse failed: {error:?}")))?;
        let Some(glyph_id) = face.glyph_index(ch) else {
            return Ok(None);
        };
        if glyph_id.0 == 0 {
            return Ok(None);
        }
        let advance_width = i32::from(face.glyph_hor_advance(glyph_id).unwrap_or(0));
        let glyf = face.raw_face().table(Tag::from_bytes(b"glyf")).is_some();
        let mut builder = OutlineCollector {
            snap: glyf,
            ..OutlineCollector::default()
        };
        face.outline_glyph(glyph_id, &mut builder);
        if builder.vertices.is_empty() {
            return Ok(Some(ParsedGlyph {
                shape: Vec::new(),
                advance_width,
            }));
        }
        let contours = flatten_curves(&builder.vertices, flatness);
        let shape = contours_to_expolygons(contours);
        Ok(Some(ParsedGlyph {
            shape,
            advance_width,
        }))
    }
}

pub(crate) struct ParsedGlyph {
    pub(crate) shape: Vec<ExPolygon>,
    pub(crate) advance_width: i32,
}

#[derive(Clone, Copy, Debug)]
enum VertexKind {
    Move,
    Line,
    Curve {
        cx: f32,
        cy: f32,
    },
    Cubic {
        cx1: f32,
        cy1: f32,
        cx2: f32,
        cy2: f32,
    },
}

#[derive(Clone, Copy, Debug)]
struct StbVertex {
    kind: VertexKind,
    x: f32,
    y: f32,
}

#[derive(Default)]
struct OutlineCollector {
    vertices: Vec<StbVertex>,
    contour_start: Option<(f32, f32)>,
    snap: bool,
}

impl OutlineCollector {
    fn x(&self, value: f32) -> f32 {
        if self.snap { value.floor() } else { value }
    }
}

impl OutlineCollector {
    fn last_point(&self) -> Option<(f32, f32)> {
        self.vertices.last().map(|vertex| (vertex.x, vertex.y))
    }
}

impl OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = (self.x(x), self.x(y));
        self.contour_start = Some((x, y));
        self.vertices.push(StbVertex {
            kind: VertexKind::Move,
            x,
            y,
        });
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = (self.x(x), self.x(y));
        self.vertices.push(StbVertex {
            kind: VertexKind::Line,
            x,
            y,
        });
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = (self.x(x1), self.x(y1));
        let (x, y) = (self.x(x), self.x(y));
        self.vertices.push(StbVertex {
            kind: VertexKind::Curve { cx: x1, cy: y1 },
            x,
            y,
        });
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = (self.x(x1), self.x(y1));
        let (x2, y2) = (self.x(x2), self.x(y2));
        let (x, y) = (self.x(x), self.x(y));
        self.vertices.push(StbVertex {
            kind: VertexKind::Cubic {
                cx1: x1,
                cy1: y1,
                cx2: x2,
                cy2: y2,
            },
            x,
            y,
        });
    }

    fn close(&mut self) {
        // stbtt_GetGlyphShape closes every contour explicitly; glyf already emits
        // the closing segment, CFF only calls close().
        let Some(start) = self.contour_start.take() else {
            return;
        };
        if self.last_point() != Some(start) {
            self.vertices.push(StbVertex {
                kind: VertexKind::Line,
                x: start.0,
                y: start.1,
            });
        }
    }
}

fn tessellate_curve(
    points: &mut Vec<(f32, f32)>,
    (x0, y0, x1, y1, x2, y2): (f32, f32, f32, f32, f32, f32),
    flatness_squared: f32,
    n: i32,
) {
    let mx = (x0 + 2.0 * x1 + x2) / 4.0;
    let my = (y0 + 2.0 * y1 + y2) / 4.0;
    let dx = (x0 + x2) / 2.0 - mx;
    let dy = (y0 + y2) / 2.0 - my;
    if n > 16 {
        return;
    }
    if dx * dx + dy * dy > flatness_squared {
        tessellate_curve(
            points,
            (x0, y0, (x0 + x1) / 2.0, (y0 + y1) / 2.0, mx, my),
            flatness_squared,
            n + 1,
        );
        tessellate_curve(
            points,
            (mx, my, (x1 + x2) / 2.0, (y1 + y2) / 2.0, x2, y2),
            flatness_squared,
            n + 1,
        );
    } else {
        points.push((x2, y2));
    }
}

fn tessellate_cubic(
    points: &mut Vec<(f32, f32)>,
    (x0, y0, x1, y1, x2, y2, x3, y3): (f32, f32, f32, f32, f32, f32, f32, f32),
    flatness_squared: f32,
    n: i32,
) {
    let (dx0, dy0) = (x1 - x0, y1 - y0);
    let (dx1, dy1) = (x2 - x1, y2 - y1);
    let (dx2, dy2) = (x3 - x2, y3 - y2);
    let (dx, dy) = (x3 - x0, y3 - y0);
    let longlen = (f64::from(dx0 * dx0 + dy0 * dy0).sqrt()
        + f64::from(dx1 * dx1 + dy1 * dy1).sqrt()
        + f64::from(dx2 * dx2 + dy2 * dy2).sqrt()) as f32;
    let shortlen = f64::from(dx * dx + dy * dy).sqrt() as f32;
    let flatness = longlen * longlen - shortlen * shortlen;
    if n > 16 || flatness <= flatness_squared {
        if n <= 16 {
            points.push((x3, y3));
        }
        return;
    }
    let (x01, y01) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (x12, y12) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    let (x23, y23) = ((x2 + x3) / 2.0, (y2 + y3) / 2.0);
    let (xa, ya) = ((x01 + x12) / 2.0, (y01 + y12) / 2.0);
    let (xb, yb) = ((x12 + x23) / 2.0, (y12 + y23) / 2.0);
    let (mx, my) = ((xa + xb) / 2.0, (ya + yb) / 2.0);
    tessellate_cubic(
        points,
        (x0, y0, x01, y01, xa, ya, mx, my),
        flatness_squared,
        n + 1,
    );
    tessellate_cubic(
        points,
        (mx, my, xb, yb, x23, y23, x3, y3),
        flatness_squared,
        n + 1,
    );
}

fn flatten_curves(vertices: &[StbVertex], flatness: f32) -> Vec<Vec<(f32, f32)>> {
    let flatness_squared = flatness * flatness;
    let mut contours = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    for vertex in vertices {
        match vertex.kind {
            VertexKind::Move => {
                if !current.is_empty() {
                    contours.push(std::mem::take(&mut current));
                }
                x = vertex.x;
                y = vertex.y;
                current.push((x, y));
            }
            VertexKind::Line => {
                x = vertex.x;
                y = vertex.y;
                current.push((x, y));
            }
            VertexKind::Curve { cx, cy } => {
                tessellate_curve(
                    &mut current,
                    (x, y, cx, cy, vertex.x, vertex.y),
                    flatness_squared,
                    0,
                );
                x = vertex.x;
                y = vertex.y;
            }
            VertexKind::Cubic { cx1, cy1, cx2, cy2 } => {
                tessellate_cubic(
                    &mut current,
                    (x, y, cx1, cy1, cx2, cy2, vertex.x, vertex.y),
                    flatness_squared,
                    0,
                );
                x = vertex.x;
                y = vertex.y;
            }
        }
    }
    if !current.is_empty() {
        contours.push(current);
    }
    contours
}

fn to_point(point: (f32, f32)) -> Point {
    Point::new(
        (f64::from(point.0) / SHAPE_SCALE).round() as i64,
        (f64::from(point.1) / SHAPE_SCALE).round() as i64,
    )
}

fn contours_to_expolygons(contours: Vec<Vec<(f32, f32)>>) -> Vec<ExPolygon> {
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
    crate::emboss::heal::heal_polygons(&polygons, crate::geometry::FillRule::NonZero, 10).expolygons
}

pub(crate) fn flatness_for(info: FontInfo, height: f32) -> f32 {
    (info.ascent as f32 * RESOLUTION / height).max(RESOLUTION)
}
