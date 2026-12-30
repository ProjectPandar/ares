//! `NSVGUtils.cpp` linearization, fill/stroke healing and `GLGizmoSVG.cpp` warnings.

use super::super::heal;
use super::style::{SvgFillRule, SvgLineCap, SvgLineJoin, SvgPaintType};
use super::{SvgImage, SvgLineParams, SvgPath, SvgShape};
use crate::emboss::{EmbossError, TextGlyphShape};
use crate::geometry::{
    EndType, ExPolygon, FillRule, JoinType, Point, Polygon, Polyline, offset_lines,
};

fn to_coor(value: f32, scale: f64) -> i64 {
    (f64::from(value) * scale).round() as i64
}

fn is_approx(a: f32, b: f32, precision: f32) -> bool {
    (f64::from(a) - f64::from(b)).abs() < f64::from(precision)
}

fn is_line(p: &[f32], precision: f32) -> bool {
    let dx_3 = (p[6] - p[0]) / 3.0;
    let dy_3 = (p[7] - p[1]) / 3.0;
    is_approx(p[2], p[0] + dx_3, precision)
        && is_approx(p[4], p[6] - dx_3, precision)
        && is_approx(p[3], p[1] + dy_3, precision)
        && is_approx(p[5], p[7] - dy_3, precision)
}

fn need_flattening(tess_tol: f32, p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], p4: [f32; 2]) -> bool {
    let det = |f: [f32; 2], s: [f32; 2]| (f[0] * s[1] - f[1] * s[0]).abs();
    let pd = [p4[0] - p1[0], p4[1] - p1[1]];
    let pd2 = [p2[0] - p4[0], p2[1] - p4[1]];
    let pd3 = [p3[0] - p4[0], p3[1] - p4[1]];
    let d2 = det(pd2, pd);
    let d3 = det(pd3, pd);
    let d23 = d2 + d3;
    d23 * d23 >= tess_tol * (pd[0] * pd[0] + pd[1] * pd[1])
}

fn flatten_cubic_bez(
    points: &mut Vec<Point>,
    tess_tol: f32,
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    p4: [f32; 2],
    level: i32,
) {
    if !need_flattening(tess_tol, p1, p2, p3, p4) {
        points.push(Point::new(p4[0].round() as i64, p4[1].round() as i64));
        return;
    }
    let level = level - 1;
    if level == 0 {
        return;
    }
    let p12 = [(p1[0] + p2[0]) * 0.5, (p1[1] + p2[1]) * 0.5];
    let p23 = [(p2[0] + p3[0]) * 0.5, (p2[1] + p3[1]) * 0.5];
    let p34 = [(p3[0] + p4[0]) * 0.5, (p3[1] + p4[1]) * 0.5];
    let p123 = [(p12[0] + p23[0]) * 0.5, (p12[1] + p23[1]) * 0.5];
    let p234 = [(p23[0] + p34[0]) * 0.5, (p23[1] + p34[1]) * 0.5];
    let p1234 = [(p123[0] + p234[0]) * 0.5, (p123[1] + p234[1]) * 0.5];
    flatten_cubic_bez(points, tess_tol, p1, p12, p123, p1234, level);
    flatten_cubic_bez(points, tess_tol, p1234, p234, p34, p4, level);
}

struct LinesPath {
    polygons: Vec<Polygon>,
    polylines: Vec<Polyline>,
}

fn remove_same_neighbor_polygon(polygon: &mut Polygon) {
    let points = polygon.points();
    if points.is_empty() {
        return;
    }
    let mut deduplicated: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if deduplicated.last() != Some(&point) {
            deduplicated.push(point);
        }
    }
    if deduplicated.len() > 1 && deduplicated.first() == deduplicated.last() {
        deduplicated.pop();
    }
    *polygon = Polygon::new(deduplicated);
}

fn remove_same_neighbor_polyline(polyline: &mut Polyline) {
    let points = polyline.points();
    if points.is_empty() {
        return;
    }
    let mut deduplicated: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if deduplicated.last() != Some(&point) {
            deduplicated.push(point);
        }
    }
    *polyline = Polyline::new(deduplicated);
}

fn linearize_path(paths: &[SvgPath], param: &SvgLineParams) -> LinesPath {
    let mut polygons = Vec::new();
    let mut polylines = Vec::new();
    for path in paths {
        if path.pts.is_empty() {
            continue;
        }
        let mut points = Vec::new();
        points.push(Point::new(
            to_coor(path.pts[0][0], param.scale),
            to_coor(path.pts[0][1], param.scale),
        ));
        let path_size = path.pts.len().saturating_sub(1);
        let mut index = 0;
        while index < path_size {
            let p = &path.pts[index..];
            if p.len() >= 4 {
                let p0 = [
                    p[0][0], p[0][1], p[1][0], p[1][1], p[2][0], p[2][1], p[3][0], p[3][1],
                ];
                if is_line(&p0, 1e-4) {
                    points.push(Point::new(
                        to_coor(p[3][0], param.scale),
                        to_coor(p[3][1], param.scale),
                    ));
                    index += 3;
                    continue;
                }
                let scale = param.scale as f32;
                let p1 = [p[0][0] * scale, p[0][1] * scale];
                let p2 = [p[1][0] * scale, p[1][1] * scale];
                let p3 = [p[2][0] * scale, p[2][1] * scale];
                let p4 = [p[3][0] * scale, p[3][1] * scale];
                flatten_cubic_bez(
                    &mut points,
                    param.tesselation_tolerance as f32,
                    p1,
                    p2,
                    p3,
                    p4,
                    param.max_level,
                );
            }
            index += 3;
        }
        if points.is_empty() {
            continue;
        }
        if param.is_y_negative {
            for point in &mut points {
                *point = Point::new(point.x(), -point.y());
            }
        }
        if path.closed {
            polygons.push(Polygon::new(points));
        } else {
            polylines.push(Polyline::new(points));
        }
    }
    for polygon in &mut polygons {
        remove_same_neighbor_polygon(polygon);
    }
    polygons.retain(|polygon| polygon.points().len() > 2);
    for polyline in &mut polylines {
        remove_same_neighbor_polyline(polyline);
    }
    polylines.retain(|polyline| polyline.points().len() > 1);
    LinesPath {
        polygons,
        polylines,
    }
}

fn fill_to_expolygons(
    lines: &LinesPath,
    shape: &SvgShape,
    param: &SvgLineParams,
) -> (Vec<ExPolygon>, bool) {
    let mut fill = lines.polygons.clone();
    for polyline in &lines.polylines {
        fill.push(Polygon::new(polyline.points().to_vec()));
    }
    if fill.is_empty() {
        return (Vec::new(), false);
    }
    let rule = if shape.fill_rule == SvgFillRule::EvenOdd {
        FillRule::EvenOdd
    } else {
        FillRule::NonZero
    };
    match heal::heal_polygons(&fill, rule, param.max_heal_iteration) {
        Ok(healed) => (healed.expolygons, healed.is_healed),
        Err(_) => (Vec::new(), false),
    }
}

struct DashesParam {
    dash_array: [f32; 8],
    dash_count: usize,
    is_line: bool,
    dash_index: usize,
    dash_length: f32,
}

impl DashesParam {
    fn new(shape: &SvgShape, scale: f64) -> Self {
        let count = shape.stroke_dash_array.len().min(8);
        let mut dash_array = [0.0_f32; 8];
        for (index, dash) in shape.stroke_dash_array.iter().take(count).enumerate() {
            dash_array[index] = (f64::from(*dash) * scale) as f32;
        }
        let mut all_dash_length: f32 = dash_array[..count].iter().sum();
        if count % 2 == 1 {
            all_dash_length *= 2.0;
        }
        let mut dash_offset =
            ((f64::from(shape.stroke_dash_offset) * scale) as f32) % all_dash_length;
        if dash_offset < 0.0 {
            dash_offset += all_dash_length;
        }
        let mut dash_index = 0usize;
        let mut is_line = true;
        while dash_offset > dash_array[dash_index] {
            dash_offset -= dash_array[dash_index];
            dash_index = (dash_index + 1) % count;
            is_line = !is_line;
        }
        Self {
            dash_array,
            dash_count: count,
            is_line,
            dash_index,
            dash_length: dash_array[dash_index] - dash_offset,
        }
    }
}

fn point_mul(point: Point, factor: f32) -> Point {
    Point::new(
        (point.x() as f64 * f64::from(factor)).round() as i64,
        (point.y() as f64 * f64::from(factor)).round() as i64,
    )
}

fn to_dashes(polyline: &Polyline, param: &DashesParam) -> Vec<Polyline> {
    let mut dashes = Vec::new();
    let mut dash: Vec<Point> = Vec::new();
    let mut is_line = param.is_line;
    let mut dash_index = param.dash_index;
    let mut dash_length = param.dash_length;
    let mut prev_point = Point::new(0, 0);
    for (index, &point) in polyline.points().iter().enumerate() {
        if index == 0 {
            prev_point = point;
            continue;
        }
        let mut diff = Point::new(point.x() - prev_point.x(), point.y() - prev_point.y());
        let mut line_segment_length =
            ((diff.x() as f32) * (diff.x() as f32) + (diff.y() as f32) * (diff.y() as f32)).sqrt();
        while dash_length < line_segment_length {
            let d = dash_length / line_segment_length;
            let move_point = point_mul(diff, d);
            let intermediate = Point::new(
                prev_point.x() + move_point.x(),
                prev_point.y() + move_point.y(),
            );
            if is_line {
                if dash.is_empty() {
                    dashes.push(Polyline::new(vec![prev_point, intermediate]));
                } else {
                    dash.push(prev_point);
                    dash.push(intermediate);
                    dashes.push(Polyline::new(std::mem::take(&mut dash)));
                }
            }
            diff = Point::new(diff.x() - move_point.x(), diff.y() - move_point.y());
            line_segment_length -= dash_length;
            prev_point = intermediate;
            is_line = !is_line;
            dash_index = (dash_index + 1) % param.dash_count;
            dash_length = param.dash_array[dash_index];
        }
        if is_line {
            dash.push(prev_point);
        }
        dash_length -= line_segment_length;
        prev_point = point;
    }
    if is_line {
        dash.push(prev_point);
        dashes.push(Polyline::new(dash));
    }
    dashes
}

fn stroke_to_expolygons(
    lines: &LinesPath,
    shape: &SvgShape,
    param: &SvgLineParams,
) -> (Vec<ExPolygon>, bool) {
    let join = match shape.stroke_line_join {
        SvgLineJoin::Bevel => JoinType::Square,
        SvgLineJoin::Miter => JoinType::Miter,
        SvgLineJoin::Round => JoinType::Round,
    };
    let mut miter = f64::from(shape.miter_limit) * param.scale;
    if join == JoinType::Round {
        miter = param.tesselation_tolerance.powf(1.0 / 3.0);
    }
    let stroke_width = (f64::from(shape.stroke_width) * param.scale) as f32;
    let end = match shape.stroke_line_cap {
        SvgLineCap::Butt => EndType::Butt,
        SvgLineCap::Round => EndType::Round,
        SvgLineCap::Square => EndType::Square,
    };
    let mut result: Vec<Polygon> = Vec::new();
    if !shape.stroke_dash_array.is_empty() {
        let params = DashesParam::new(shape, param.scale);
        let mut dashes: Vec<Polyline> = Vec::new();
        for polyline in &lines.polylines {
            dashes.extend(to_dashes(polyline, &params));
        }
        for polygon in &lines.polygons {
            let points = polygon.points();
            if points.is_empty() {
                continue;
            }
            let mut closed = points.to_vec();
            closed.push(points[0]);
            dashes.extend(to_dashes(&Polyline::new(closed), &params));
        }
        let paths: Vec<Polygon> = dashes
            .into_iter()
            .map(|polyline| Polygon::new(polyline.into_points()))
            .collect();
        if let Ok(offset) = offset_lines(&paths, stroke_width / 2.0, join, miter, (end, 0.0)) {
            result.extend(offset);
        }
    } else {
        if let Ok(offset) = offset_lines(
            &lines.polygons,
            stroke_width / 2.0,
            join,
            miter,
            (EndType::Joined, 0.0),
        ) {
            result.extend(offset);
        }
        let paths: Vec<Polygon> = lines
            .polylines
            .iter()
            .map(|polyline| Polygon::new(polyline.points().to_vec()))
            .collect();
        if let Ok(offset) = offset_lines(&paths, stroke_width / 2.0, join, miter, (end, 0.0)) {
            result.extend(offset);
        }
    }
    match heal::heal_polygons(&result, FillRule::NonZero, param.max_heal_iteration) {
        Ok(healed) => (healed.expolygons, healed.is_healed),
        Err(_) => (Vec::new(), false),
    }
}

/// `create_shape_with_ids` without the final centering (`NSVGUtils.cpp:38-70`).
pub fn create_shape_with_ids(
    image: &SvgImage,
    param: &SvgLineParams,
) -> Result<Vec<TextGlyphShape>, EmbossError> {
    let mut result = Vec::new();
    for (shape_id, shape) in image.shapes.iter().enumerate() {
        if !shape.visible {
            continue;
        }
        let fill_used = shape.fill.kind != SvgPaintType::None;
        let stroke_used = shape.stroke.kind != SvgPaintType::None && shape.stroke_width > 1e-5;
        if !fill_used && !stroke_used {
            continue;
        }
        let lines = linearize_path(&shape.paths, param);
        if fill_used {
            let (expolygons, is_healed) = fill_to_expolygons(&lines, shape, param);
            result.push(TextGlyphShape {
                id: (2 * shape_id) as u32,
                is_healed,
                expolygons,
            });
        }
        if stroke_used {
            let (expolygons, is_healed) = stroke_to_expolygons(&lines, shape, param);
            result.push(TextGlyphShape {
                id: (2 * shape_id + 1) as u32,
                is_healed,
                expolygons,
            });
        }
    }
    Ok(result)
}
