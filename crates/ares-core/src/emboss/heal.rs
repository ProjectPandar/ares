//! Polygon healing and union helpers (`Emboss.cpp:431-775,1340-1365`).

use super::EmbossError;
use super::shape::ExPolygonsWithId;
use crate::geometry::{
    ExPolygon, FillRule, JoinType, Point, Polygon, difference_ex_polygons, offset_expolygons,
    union_even_odd_polygons_paths, union_ex, union_expolygons, union_polygons_paths,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HealedExPolygons {
    pub(crate) expolygons: Vec<ExPolygon>,
    pub(crate) is_healed: bool,
}

fn distance_squared(a: Point, b: Point) -> f64 {
    let dx = (a.x() - b.x()) as f64;
    let dy = (a.y() - b.y()) as f64;
    dx * dx + dy * dy
}

fn distance_from_line_squared(point: Point, a: Point, b: Point) -> f64 {
    let aa = (a.y() - b.y()) as f64;
    let bb = (b.x() - a.x()) as f64;
    let cc =
        aa * point.x() as f64 + bb * point.y() as f64 - (aa * a.x() as f64 + bb * a.y() as f64);
    (cc * cc) / (aa * aa + bb * bb)
}

fn slopes_near_collinear(a: Point, b: Point, c: Point, dist2: f64) -> bool {
    if (a.x() - b.x()).abs() > (a.y() - b.y()).abs() {
        if (a.x() > b.x()) == (a.x() < c.x()) {
            return distance_from_line_squared(a, b, c) < dist2;
        }
        if (b.x() > a.x()) == (b.x() < c.x()) {
            return distance_from_line_squared(b, a, c) < dist2;
        }
        return distance_from_line_squared(c, a, b) < dist2;
    }
    if (a.y() > b.y()) == (a.y() < c.y()) {
        return distance_from_line_squared(a, b, c) < dist2;
    }
    if (b.y() > a.y()) == (b.y() < c.y()) {
        return distance_from_line_squared(b, a, c) < dist2;
    }
    distance_from_line_squared(c, a, b) < dist2
}

fn clean_polygon(points: &[Point], distance: f64) -> Vec<Point> {
    let size = points.len();
    if size == 0 {
        return Vec::new();
    }
    let mut next: Vec<usize> = (1..size).chain(std::iter::once(0)).collect();
    let mut prev: Vec<usize> = (0..size)
        .map(|i| if i == 0 { size - 1 } else { i - 1 })
        .collect();
    let mut done = vec![false; size];
    let exclude = |op: usize, next: &mut [usize], prev: &mut [usize], done: &mut [bool]| {
        let result = prev[op];
        next[result] = next[op];
        prev[next[op]] = result;
        done[result] = false;
        result
    };
    let dist2 = distance * distance;
    let mut op = 0;
    let mut count = size;
    while !done[op] && next[op] != prev[op] {
        if distance_squared(points[op], points[prev[op]]) <= dist2 {
            op = exclude(op, &mut next, &mut prev, &mut done);
            count -= 1;
        } else if distance_squared(points[prev[op]], points[next[op]]) <= dist2 {
            exclude(next[op], &mut next, &mut prev, &mut done);
            op = exclude(op, &mut next, &mut prev, &mut done);
            count = count.saturating_sub(2);
        } else if slopes_near_collinear(points[prev[op]], points[op], points[next[op]], dist2) {
            op = exclude(op, &mut next, &mut prev, &mut done);
            count -= 1;
        } else {
            done[op] = true;
            op = next[op];
        }
    }
    if count < 3 {
        return Vec::new();
    }
    let mut output = Vec::with_capacity(count);
    for _ in 0..count {
        output.push(points[op]);
        op = next[op];
    }
    output
}

fn clean_fill_polygon(polygon: &Polygon) -> Polygon {
    Polygon::new(clean_polygon(polygon.points(), 1.415))
}

fn remove_same_neighbor_polygon(points: &[Point]) -> (Vec<Point>, bool) {
    if points.is_empty() {
        return (Vec::new(), false);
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
    let changed = deduplicated.len() != points.len();
    (deduplicated, changed)
}

fn remove_same_neighbor(shape: &mut Vec<ExPolygon>) -> bool {
    if shape.is_empty() {
        return false;
    }
    let mut remove_from_holes = false;
    let mut remove_from_contour = false;
    for expolygon in shape.iter_mut() {
        let (contour, contour_changed) = remove_same_neighbor_polygon(expolygon.contour().points());
        remove_from_contour |= contour_changed;
        let mut holes = Vec::with_capacity(expolygon.holes().len());
        for hole in expolygon.holes() {
            let (points, changed) = remove_same_neighbor_polygon(hole.points());
            remove_from_holes |= changed;
            if points.len() > 2 {
                holes.push(Polygon::new(points));
            } else {
                remove_from_holes = true;
            }
        }
        *expolygon = ExPolygon::new(Polygon::new(contour), holes);
    }
    if remove_from_contour {
        shape.retain(|expolygon| expolygon.contour().points().len() > 2);
    }
    remove_from_holes || remove_from_contour
}

fn duplicate_points(shape: &[ExPolygon]) -> Vec<Point> {
    let mut counts: std::collections::BTreeMap<(i64, i64), (Point, usize)> =
        std::collections::BTreeMap::new();
    for expolygon in shape {
        for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
            for &point in polygon.points() {
                counts
                    .entry((point.x(), point.y()))
                    .and_modify(|entry| entry.1 += 1)
                    .or_insert((point, 1));
            }
        }
    }
    counts
        .into_values()
        .filter(|(_, count)| *count > 1)
        .map(|(point, _)| point)
        .collect()
}

fn rectangle_points(offset_min: i64, offset_max: i64) -> Vec<Point> {
    vec![
        Point::new(offset_min, offset_min),
        Point::new(offset_max, offset_min),
        Point::new(offset_max, offset_max),
        Point::new(offset_min, offset_max),
    ]
}

fn heal_expolygons(shape: &mut Vec<ExPolygon>, max_iteration: u32) -> bool {
    if shape.is_empty() {
        return true;
    }
    remove_same_neighbor(shape);
    let mut iteration = max_iteration;
    loop {
        if iteration == 0 {
            break;
        }
        iteration -= 1;
        let duplicates = duplicate_points(shape);
        if duplicates.is_empty() {
            return true;
        }
        let holes: Vec<Polygon> = duplicates
            .iter()
            .map(|point| {
                Polygon::new(
                    rectangle_points(-1, 1)
                        .into_iter()
                        .map(|offset| Point::new(point.x() + offset.x(), point.y() + offset.y()))
                        .collect(),
                )
            })
            .collect();
        match difference_ex_polygons(shape, &holes) {
            Ok(diff) => *shape = diff,
            Err(_) => return false,
        }
    }
    duplicate_points(shape).is_empty()
}

pub(crate) fn heal_polygons(
    shape: &[Polygon],
    fill: FillRule,
    max_iteration: u32,
) -> Result<HealedExPolygons, EmbossError> {
    let mut polygons = if fill == FillRule::EvenOdd {
        union_even_odd_polygons_paths(shape)
    } else {
        union_polygons_paths(shape)
    }
    .map_err(|error| EmbossError::InvalidInput(format!("glyph union failed: {error:?}")))?;
    for polygon in &mut polygons {
        *polygon = clean_fill_polygon(polygon);
    }
    polygons.retain(|polygon| polygon.points().len() >= 3);
    if polygons.is_empty() {
        return Ok(HealedExPolygons {
            expolygons: Vec::new(),
            is_healed: false,
        });
    }
    // Upstream unions 3x3 rectangles around duplicate corners before the final union.
    let pseudo = polygons
        .iter()
        .map(|polygon| ExPolygon::new(polygon.clone(), Vec::new()))
        .collect::<Vec<_>>();
    let duplicates = duplicate_points(&pseudo);
    for point in duplicates {
        polygons.push(Polygon::new(
            rectangle_points(-1, 1)
                .into_iter()
                .map(|offset| Point::new(point.x() + offset.x(), point.y() + offset.y()))
                .collect(),
        ));
    }
    let mut expolygons = union_ex(&polygons, fill)
        .map_err(|error| EmbossError::InvalidInput(format!("glyph union failed: {error:?}")))?;
    let is_healed = heal_expolygons(&mut expolygons, max_iteration);
    Ok(HealedExPolygons {
        expolygons,
        is_healed,
    })
}

pub(crate) fn union_with_delta(
    shapes: &[ExPolygonsWithId],
    delta: f32,
    max_iteration: u32,
) -> Result<HealedExPolygons, EmbossError> {
    let mut expanded = Vec::new();
    for shape in shapes {
        if shape.expoly.is_empty() {
            continue;
        }
        expanded.extend(
            offset_expolygons(&shape.expoly, delta, JoinType::Miter, 3.0).map_err(|error| {
                EmbossError::InvalidInput(format!("emboss offset failed: {error:?}"))
            })?,
        );
    }
    let mut joined = union_expolygons(&expanded, &[])
        .map_err(|error| EmbossError::InvalidInput(format!("emboss union failed: {error:?}")))?;
    joined = offset_expolygons(&joined, -delta, JoinType::Miter, 3.0)
        .map_err(|error| EmbossError::InvalidInput(format!("emboss offset failed: {error:?}")))?;
    let healed = heal_expolygons(&mut joined, max_iteration);
    let is_healed = healed && shapes.iter().all(|shape| shape.is_healed);
    Ok(HealedExPolygons {
        expolygons: joined,
        is_healed,
    })
}
