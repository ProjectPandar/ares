//! `ExclusionVolumeTravelAvoidance.cpp` point/segment predicates.

use crate::geometry::{ExPolygon, Point, Polygon, point_in_polygon};

const T_EPSILON: f64 = 1e-9;

pub(super) fn point_in_expolygons(
    expolygons: &[ExPolygon],
    point: Point,
    border_result: bool,
) -> bool {
    expolygons
        .iter()
        .any(|expolygon| expolygon_contains(expolygon, point, border_result))
}

fn expolygon_contains(expolygon: &ExPolygon, point: Point, border_result: bool) -> bool {
    if !polygon_contains(expolygon.contour(), point, border_result) {
        return false;
    }
    !expolygon
        .holes()
        .iter()
        .any(|hole| polygon_contains(hole, point, !border_result))
}

fn polygon_contains(polygon: &Polygon, point: Point, border_result: bool) -> bool {
    match point_in_polygon(point, polygon.points()) {
        -1 => border_result,
        count => count % 2 == 1,
    }
}

fn point_on_expolygons_boundary(expolygons: &[ExPolygon], point: Point, epsilon: f64) -> bool {
    expolygons.iter().any(|expolygon| {
        expolygon.contour().on_boundary(point, epsilon)
            || expolygon
                .holes()
                .iter()
                .any(|hole| hole.on_boundary(point, epsilon))
    })
}

pub(super) fn point_in_expolygons_interior(
    expolygons: &[ExPolygon],
    point: Point,
    epsilon: f64,
) -> bool {
    point_in_expolygons(expolygons, point, false)
        && !point_on_expolygons_boundary(expolygons, point, epsilon)
}

pub(super) fn line_intersection_t(a: Point, b: Point, c: Point, d: Point) -> Option<f64> {
    let px = a.x() as f64;
    let py = a.y() as f64;
    let rx = (b.x() - a.x()) as f64;
    let ry = (b.y() - a.y()) as f64;
    let qx = c.x() as f64 - px;
    let qy = c.y() as f64 - py;
    let sx = (d.x() - c.x()) as f64;
    let sy = (d.y() - c.y()) as f64;
    let denominator = rx * sy - ry * sx;
    if denominator.abs() < T_EPSILON {
        return None;
    }
    let candidate_t = (qx * sy - qy * sx) / denominator;
    let u = (qx * ry - qy * rx) / denominator;
    if candidate_t < -T_EPSILON
        || candidate_t > 1.0 + T_EPSILON
        || u < -T_EPSILON
        || u > 1.0 + T_EPSILON
    {
        return None;
    }
    Some(candidate_t.clamp(0.0, 1.0))
}

fn add_unique_param(params: &mut Vec<f64>, t: f64) {
    let clamped = t.clamp(0.0, 1.0);
    if !params
        .iter()
        .any(|&value| (value - clamped).abs() < T_EPSILON)
    {
        params.push(clamped);
    }
}

fn contour_intersection_params(a: Point, b: Point, polygon: &Polygon, params: &mut Vec<f64>) {
    let points = polygon.points();
    if points.len() < 2 {
        return;
    }
    let mut intersections: Vec<f64> = Vec::new();
    for edge_index in 0..points.len() {
        let c = points[edge_index];
        let d = points[(edge_index + 1) % points.len()];
        if let Some(t) = line_intersection_t(a, b, c, d)
            && !intersections
                .iter()
                .any(|&other| (other - t).abs() < T_EPSILON)
        {
            intersections.push(t);
        }
    }
    for t in intersections {
        add_unique_param(params, t);
    }
}

fn boundary_params_for_segment(a: Point, b: Point, expolygons: &[ExPolygon]) -> Vec<f64> {
    let mut params = vec![0.0, 1.0];
    for expolygon in expolygons {
        contour_intersection_params(a, b, expolygon.contour(), &mut params);
        for hole in expolygon.holes() {
            contour_intersection_params(a, b, hole, &mut params);
        }
    }
    params.sort_by(f64::total_cmp);
    params
}

pub(super) fn interpolate(a: Point, b: Point, t: f64) -> Point {
    Point::new(
        (a.x() as f64 + t * (b.x() - a.x()) as f64) as i64,
        (a.y() as f64 + t * (b.y() - a.y()) as f64) as i64,
    )
}

pub(super) fn segment_enters_expolygons_interior(
    a: Point,
    b: Point,
    expolygons: &[ExPolygon],
    epsilon: f64,
) -> bool {
    if expolygons.is_empty() {
        return false;
    }
    if point_in_expolygons_interior(expolygons, a, epsilon)
        || point_in_expolygons_interior(expolygons, b, epsilon)
    {
        return true;
    }
    let params = boundary_params_for_segment(a, b, expolygons);
    for pair in params.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        if high - low < T_EPSILON {
            continue;
        }
        let midpoint = interpolate(a, b, 0.5 * (low + high));
        if point_in_expolygons_interior(expolygons, midpoint, epsilon) {
            return true;
        }
    }
    false
}

pub(super) fn first_interior_param_for_segment(
    a: Point,
    b: Point,
    expolygons: &[ExPolygon],
    epsilon: f64,
) -> Option<f64> {
    if expolygons.is_empty() {
        return None;
    }
    if point_in_expolygons_interior(expolygons, a, epsilon) {
        return Some(0.0);
    }
    let params = boundary_params_for_segment(a, b, expolygons);
    for pair in params.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        if high - low < T_EPSILON {
            continue;
        }
        let midpoint = interpolate(a, b, 0.5 * (low + high));
        if point_in_expolygons_interior(expolygons, midpoint, epsilon) {
            return Some(low);
        }
    }
    point_in_expolygons_interior(expolygons, b, epsilon).then_some(1.0)
}

pub(super) fn segment_inside_bed(a: Point, b: Point, valid_bed: &[ExPolygon]) -> bool {
    if valid_bed.is_empty() {
        return true;
    }
    if !point_in_expolygons(valid_bed, a, true) || !point_in_expolygons(valid_bed, b, true) {
        return false;
    }
    let params = boundary_params_for_segment(a, b, valid_bed);
    for pair in params.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        if high - low < T_EPSILON {
            continue;
        }
        let midpoint = interpolate(a, b, 0.5 * (low + high));
        if !point_in_expolygons(valid_bed, midpoint, false) {
            return false;
        }
    }
    true
}

pub(super) fn routed_polyline_inside_bed(
    points: &[Point],
    valid_bed: &[ExPolygon],
    allow_start_outside: bool,
    allow_end_outside: bool,
) -> bool {
    if valid_bed.is_empty() {
        return true;
    }
    let last_idx = points.len() - 1;
    for (idx, &point) in points.iter().enumerate() {
        if (idx == 0 && allow_start_outside) || (idx == last_idx && allow_end_outside) {
            continue;
        }
        if !point_in_expolygons(valid_bed, point, true) {
            return false;
        }
    }
    for idx in 1..points.len() {
        if (idx == 1 && allow_start_outside) || (idx == last_idx && allow_end_outside) {
            continue;
        }
        if !segment_inside_bed(points[idx - 1], points[idx], valid_bed) {
            return false;
        }
    }
    true
}
