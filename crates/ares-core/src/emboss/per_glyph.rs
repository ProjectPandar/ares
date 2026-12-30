//! Per-glyph text projection on section contours (`TextLines.cpp:154-325`,
//! `EmbossJob.cpp:841-955`, `Emboss.cpp:1963-2030`) and `from_surface`.

use std::f64::consts::PI;

use crate::geometry::{
    BoundingBox, CoordinateScale, ExPolygon, FillRule, FloatLineDistanceTree, Point, Polygon,
    union_ex,
};
use crate::mesh_slicer::slice_mesh_ex;
use crate::{CancelToken, Point3d, Transform3d};

use super::{
    EmbossError, EmbossMesh, EmbossTextShape, TextGlyphShape, TextMeshOptions,
    shape::{self, SHAPE_SCALE},
};

const SAFE_SURFACE_OFFSET: f32 = 0.015;
const EM_2_MM: f64 = 5.0;
const SCALING_FACTOR: f64 = 1e-6;
const ASCENT_CENTER: f64 = 1.0 / 3.0;

/// One solid part of the object sliced through each text line (`ModelVolume` in `TextLines.cpp:276`).
#[derive(Clone, Debug, PartialEq)]
pub struct SurfacePart {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub transform: Transform3d,
}

#[derive(Clone)]
struct PolygonPoint {
    index: usize,
    point: Point,
}

#[derive(Clone)]
struct TextLine {
    polygon: Polygon,
    start: PolygonPoint,
    y: f32,
}

impl TextLine {
    fn empty() -> Self {
        Self {
            polygon: Polygon::new(Vec::new()),
            start: PolygonPoint {
                index: 0,
                point: Point::new(0, 0),
            },
            y: 0.0,
        }
    }
}

fn translation(x: f64, y: f64, z: f64) -> Transform3d {
    Transform3d::from_rows([
        [1.0, 0.0, 0.0, x],
        [0.0, 1.0, 0.0, y],
        [0.0, 0.0, 1.0, z],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn scaling(factor: f64) -> Transform3d {
    Transform3d::from_rows([
        [factor, 0.0, 0.0, 0.0],
        [0.0, factor, 0.0, 0.0],
        [0.0, 0.0, factor, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn rotation_y(angle: f64) -> Transform3d {
    let (sin, cos) = angle.sin_cos();
    Transform3d::from_rows([
        [cos, 0.0, sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn rotation_x_minus_90() -> Transform3d {
    Transform3d::from_rows([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn line_height(info: crate::emboss::font::FontInfo, options: &super::TextShapeOptions) -> i64 {
    let line = info.ascent - info.descent + info.linegap + options.line_gap.unwrap_or(0);
    (line as f64 / SHAPE_SCALE) as i64
}

fn align_y_offset(
    align: super::VerticalAlign,
    count_lines: usize,
    info: crate::emboss::font::FontInfo,
    options: &super::TextShapeOptions,
) -> f64 {
    let line_height = line_height(info, options);
    let ascent = (info.ascent as f64 / SHAPE_SCALE) as i64;
    let line_center = (ascent as f64 * ASCENT_CENTER).round() as i64;
    let offset = match align {
        super::VerticalAlign::Bottom => (line_height * (count_lines as i64 - 1)) as f32,
        super::VerticalAlign::Top => -ascent as f32,
        super::VerticalAlign::Center => {
            (-(line_center as f64) + (line_height * (count_lines as i64 - 1)) as f64 / 2.0) as f32
        }
    };
    f64::from(offset)
}

fn create_line_bounds(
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

struct PointWalk<'a> {
    polygon: &'a Polygon,
    distance_sq: f64,
}

impl PointWalk<'_> {
    fn step(
        &self,
        polygon_point: &mut PolygonPoint,
        index: usize,
        is_first: bool,
        is_reverse: bool,
    ) -> bool {
        let size = self.polygon.points().len();
        if size == 0 {
            return false;
        }
        let ii = (index + polygon_point.index) % size;
        let point = self.polygon.points()[ii];
        let delta_x = (point.x() - polygon_point.point.x()) as f64;
        let delta_y = (point.y() - polygon_point.point.y()) as f64;
        let distance = delta_x * delta_x + delta_y * delta_y;
        if distance < self.distance_sq {
            return false;
        }
        if is_first {
            let factor = (self.distance_sq / distance).sqrt();
            polygon_point.point = Point::new(
                polygon_point.point.x() + (delta_x * factor).round() as i64,
                polygon_point.point.y() + (delta_y * factor).round() as i64,
            );
            return true;
        }
        let ii2 = if is_reverse {
            (ii + 1) % size
        } else {
            (ii + size - 1) % size
        };
        polygon_point.index = if is_reverse { ii } else { ii2 };
        let point2 = self.polygon.points()[ii2];
        let line_x = (point2.x() - point.x()) as f64;
        let line_y = (point2.y() - point.y()) as f64;
        let a = line_x * line_x + line_y * line_y;
        let b = 2.0 * (delta_x * line_x + delta_y * line_y);
        let c = delta_x * delta_x + delta_y * delta_y - self.distance_sq;
        let discriminant = b * b - 4.0 * a * c;
        if discriminant < 0.0 {
            polygon_point.point = point;
            return true;
        }
        let discriminant = discriminant.sqrt();
        let t1 = (-b - discriminant) / (2.0 * a);
        let t2 = (-b + discriminant) / (2.0 * a);
        let t = t1.min(t2);
        if !(0.0..=1.0).contains(&t) {
            polygon_point.point = point;
            return true;
        }
        polygon_point.point = Point::new(
            point.x() + (t * line_x) as i64,
            point.y() + (t * line_y) as i64,
        );
        true
    }
}

fn point_in_forward_distance(distance: i64, point: &mut PolygonPoint, polygon: &Polygon) {
    let walk = PointWalk {
        polygon,
        distance_sq: distance as f64 * distance as f64,
    };
    let mut is_first = true;
    for i in 1..polygon.points().len() {
        if walk.step(point, i, is_first, false) {
            return;
        }
        is_first = false;
    }
}

fn point_in_reverse_distance(distance: i64, point: &mut PolygonPoint, polygon: &Polygon) {
    let walk = PointWalk {
        polygon,
        distance_sq: distance as f64 * distance as f64,
    };
    let mut is_first = true;
    for i in (1..=polygon.points().len()).rev() {
        if walk.step(point, i, is_first, true) {
            return;
        }
        is_first = false;
    }
}

fn calculate_angle(distance: i64, polygon_point: &PolygonPoint, polygon: &Polygon) -> f64 {
    let mut first = polygon_point.clone();
    let mut second = polygon_point.clone();
    point_in_forward_distance(distance, &mut first, polygon);
    point_in_reverse_distance(distance, &mut second, polygon);
    let surface_x = second.point.x() - first.point.x();
    let surface_y = second.point.y() - first.point.y();
    let normal_x = -surface_y;
    let normal_y = surface_x;
    (normal_y as f64).atan2(normal_x as f64)
}

fn sample_slice(line: &TextLine, bounds: &[Option<BoundingBox>], scale: f64) -> Vec<PolygonPoint> {
    let mut first_right_index = 0usize;
    for bb in bounds {
        let Some(bb) = bb else {
            continue;
        };
        if bb.min().x() < 0 {
            first_right_index += 1;
        } else {
            break;
        }
    }
    let mut samples = vec![
        PolygonPoint {
            index: 0,
            point: Point::new(0, 0),
        };
        bounds.len()
    ];
    let mut shapes_x_cursor: i64 = 0;
    let mut cursor = line.start.clone();
    let create_sample = |bb: &Option<BoundingBox>,
                         is_reverse: bool,
                         shapes_x_cursor: &mut i64,
                         cursor: &mut PolygonPoint|
     -> PolygonPoint {
        let Some(bb) = bb else {
            return cursor.clone();
        };
        let center = bb.center();
        let shape_distance = *shapes_x_cursor - center.x();
        *shapes_x_cursor = center.x();
        let distance_mm = shape_distance as f64 * scale;
        let distance_polygon = (distance_mm / SCALING_FACTOR).round() as i64;
        if is_reverse {
            point_in_forward_distance(distance_polygon, cursor, &line.polygon);
        } else {
            point_in_reverse_distance(distance_polygon, cursor, &line.polygon);
        }
        cursor.clone()
    };
    for index in first_right_index..bounds.len() {
        samples[index] = create_sample(&bounds[index], true, &mut shapes_x_cursor, &mut cursor);
    }
    if first_right_index < bounds.len() {
        shapes_x_cursor = bounds[first_right_index]
            .as_ref()
            .map_or(0, |bb| bb.center().x());
        cursor = samples[first_right_index].clone();
    } else {
        shapes_x_cursor = 0;
        cursor = line.start.clone();
    }
    for index_plus_one in (1..=first_right_index).rev() {
        let index = index_plus_one - 1;
        samples[index] = create_sample(&bounds[index], false, &mut shapes_x_cursor, &mut cursor);
    }
    samples
}

fn select_closest_contour(line_contours: &[Vec<ExPolygon>]) -> Result<Vec<TextLine>, EmbossError> {
    let mut result = Vec::with_capacity(line_contours.len());
    for expolygons in line_contours {
        if expolygons.is_empty() {
            result.push(TextLine::empty());
            continue;
        }
        let mut lines: Vec<[[f64; 2]; 2]> = Vec::new();
        let mut polygons: Vec<&Polygon> = Vec::new();
        for expolygon in expolygons {
            for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
                let points = polygon.points();
                if points.len() < 3 {
                    continue;
                }
                polygons.push(polygon);
                for index in 0..points.len() {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    lines.push([[a.x() as f64, a.y() as f64], [b.x() as f64, b.y() as f64]]);
                }
            }
        }
        let tree = FloatLineDistanceTree::<f64>::new(lines);
        let hit = tree.nearest_within([0.0, 0.0], f64::INFINITY);
        let Some(hit) = hit else {
            result.push(TextLine::empty());
            continue;
        };
        let mut offset = 0usize;
        let mut found = None;
        for expolygon in expolygons {
            for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
                let count = polygon.points().len();
                if hit.index >= offset && hit.index < offset + count {
                    found = Some((polygon, hit.index - offset));
                    break;
                }
                offset += count;
            }
            if found.is_some() {
                break;
            }
        }
        let Some((polygon, point_index)) = found else {
            result.push(TextLine::empty());
            continue;
        };
        result.push(TextLine {
            polygon: polygon.clone(),
            start: PolygonPoint {
                index: point_index,
                point: Point::new(hit.point[0] as i64, hit.point[1] as i64),
            },
            y: 0.0,
        });
    }
    Ok(result)
}

fn extrude_glyph(
    expolygons: &[ExPolygon],
    transform: Transform3d,
    depth_lattice: f64,
) -> Result<EmbossMesh, EmbossError> {
    let mut points: Vec<Point> = Vec::new();
    let mut polygon_sizes: Vec<usize> = Vec::new();
    for expolygon in expolygons {
        for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
            points.extend_from_slice(polygon.points());
            polygon_sizes.push(polygon.points().len());
        }
    }
    if points.is_empty() {
        return Ok(EmbossMesh {
            vertices: Vec::new(),
            indices: Vec::new(),
        });
    }
    let mut rings = Vec::with_capacity(polygon_sizes.len());
    let mut offset = 0usize;
    for &size in &polygon_sizes {
        rings.push(offset..offset + size);
        offset += size;
    }
    let coordinates: Vec<[f64; 2]> = points
        .iter()
        .map(|point| [point.x() as f64, point.y() as f64])
        .collect();
    let shape_triangles = crate::geometry::cdt::triangulate(&coordinates, &rings)
        .ok_or_else(|| EmbossError::InvalidInput("triangulation failed".into()))?;
    let shape_triangles: Vec<[u32; 3]> = shape_triangles
        .into_iter()
        .map(|triangle| [triangle[0] as u32, triangle[1] as u32, triangle[2] as u32])
        .collect();
    let count_point = points.len() as u32;
    let mut vertices = Vec::with_capacity(points.len() * 2);
    let mut back = Vec::with_capacity(points.len());
    for point in &points {
        let x = point.x() as f64;
        let y = point.y() as f64;
        let front = transform.transform_point(Point3d::new(x, y, 0.0));
        let rear = transform.transform_point(Point3d::new(x, y, depth_lattice));
        vertices.push([front.x as f32, front.y as f32, front.z as f32]);
        back.push([rear.x as f32, rear.y as f32, rear.z as f32]);
    }
    vertices.extend(back);
    let mut indices = Vec::with_capacity(shape_triangles.len() * 2 + points.len() * 2);
    for triangle in &shape_triangles {
        indices.push([triangle[0], triangle[2], triangle[1]]);
    }
    for triangle in &shape_triangles {
        indices.push([
            triangle[0] + count_point,
            triangle[1] + count_point,
            triangle[2] + count_point,
        ]);
    }
    let mut polygon_offset = 0u32;
    for size in polygon_sizes {
        let size = size as u32;
        let mut prev = polygon_offset + size - 1;
        for index in 0..size {
            let point = polygon_offset + index;
            let i1_back = prev + count_point;
            let i2_back = point + count_point;
            indices.push([point, i2_back, prev]);
            indices.push([i1_back, prev, i2_back]);
            prev = point;
        }
        polygon_offset += size;
    }
    Ok(EmbossMesh { vertices, indices })
}

fn text_lines(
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

fn line_centers(
    text: &str,
    font: &mut super::EmbossFont,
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

/// Projects text glyphs along section contours of the object's solid parts
/// (`EmbossJob.cpp:866-955`). `from_surface` shifts every glyph along its local Z.
pub fn per_glyph_mesh(
    text: &str,
    font: &mut super::EmbossFont,
    options: &TextMeshOptions,
    parts: &[SurfacePart],
    text_transform: Transform3d,
) -> Result<EmbossMesh, EmbossError> {
    if options.depth <= 0.0 {
        return Err(EmbossError::InvalidInput(
            "text depth must be positive".into(),
        ));
    }
    let shape = shape::text_shape(text, font, &options.shape)?;
    let centers = line_centers(text, font, options, &shape)?;
    let lines = text_lines(parts, text_transform, &centers)?;
    let bounds = create_line_bounds(&shape.glyphs, lines.len());
    let em_2_polygon = (EM_2_MM / SCALING_FACTOR).round() as i64;
    let depth_lattice = options.depth / shape.scale;
    let mut mesh = EmbossMesh {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let mut shape_offset = 0usize;
    for (line_index, line) in lines.iter().enumerate() {
        let line_bounds = &bounds[line_index];
        let samples = sample_slice(line, line_bounds, shape.scale);
        let angles: Vec<f64> = samples
            .iter()
            .map(|sample| calculate_angle(em_2_polygon, sample, &line.polygon))
            .collect();
        for (index, glyph_bounds) in line_bounds.iter().enumerate() {
            let Some(glyph_bounds) = glyph_bounds else {
                continue;
            };
            let center = glyph_bounds.center();
            let to_zero_x = center.x() as f64 * shape.scale;
            let mut surface_offset = if options.is_outside {
                -SAFE_SURFACE_OFFSET
            } else {
                -options.depth as f32 + SAFE_SURFACE_OFFSET
            };
            if let Some(from_surface) = options.from_surface {
                surface_offset += from_surface;
            }
            let sample = &samples[index];
            let offset_x = sample.point.x() as f64 * SCALING_FACTOR;
            let offset_y = sample.point.y() as f64 * SCALING_FACTOR;
            let transform = translation(offset_x, 0.0, -offset_y)
                .then(rotation_y(angles[index] + PI / 2.0))
                .then(translation(-to_zero_x, 0.0, f64::from(surface_offset)))
                .then(scaling(shape.scale));
            let glyph = &shape.glyphs[shape_offset + index];
            let glyph_mesh = extrude_glyph(&glyph.expolygons, transform, depth_lattice)?;
            let base = mesh.vertices.len() as u32;
            mesh.vertices.extend(glyph_mesh.vertices);
            mesh.indices.extend(
                glyph_mesh
                    .indices
                    .into_iter()
                    .map(|triangle| triangle.map(|vertex| vertex + base)),
            );
        }
        shape_offset += line_bounds.len();
    }
    Ok(mesh)
}
