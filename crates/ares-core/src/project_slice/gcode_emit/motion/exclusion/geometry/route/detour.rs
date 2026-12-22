//! Obstacle detour construction and simplification
//! (`ExclusionVolumeTravelAvoidance.cpp:34-423`).

use crate::geometry::{ExPolygon, Point, Polygon};

use super::super::predicate;

const T_EPSILON: f64 = 1e-9;

struct SegmentIntersection {
    t: f64,
    point: Point,
    edge_idx: usize,
}

fn contour_intersections(a: Point, b: Point, polygon: &Polygon) -> Vec<SegmentIntersection> {
    let points = polygon.points();
    if points.len() < 2 {
        return Vec::new();
    }
    let mut intersections = Vec::new();
    for edge_idx in 0..points.len() {
        let c = points[edge_idx];
        let d = points[(edge_idx + 1) % points.len()];
        if let Some(t) = predicate::line_intersection_t(a, b, c, d)
            && !intersections
                .iter()
                .any(|other: &SegmentIntersection| (other.t - t).abs() < T_EPSILON)
        {
            intersections.push(SegmentIntersection {
                t,
                point: predicate::interpolate(a, b, t),
                edge_idx,
            });
        }
    }
    intersections.sort_by(|lhs, rhs| lhs.t.total_cmp(&rhs.t));
    intersections
}

fn append_point(points: &mut Vec<Point>, point: Point) {
    if points.last().copied() != Some(point) {
        points.push(point);
    }
}

fn points_near(lhs: Point, rhs: Point, epsilon: f64) -> bool {
    let dx = (lhs.x() - rhs.x()) as f64;
    let dy = (lhs.y() - rhs.y()) as f64;
    dx * dx + dy * dy <= epsilon * epsilon
}

pub(super) fn replacement_matches_original_segment(
    replacement: &[Point],
    a: Point,
    b: Point,
    epsilon: f64,
) -> bool {
    replacement.len() == 2
        && points_near(replacement[0], a, epsilon)
        && points_near(replacement[1], b, epsilon)
}

fn make_forward_detour(
    a: Point,
    b: Point,
    contour: &Polygon,
    entry: &SegmentIntersection,
    exit: &SegmentIntersection,
) -> Vec<Point> {
    let points = contour.points();
    let count = points.len();
    let mut result = Vec::new();
    append_point(&mut result, a);
    append_point(&mut result, entry.point);
    let mut idx = (entry.edge_idx + 1) % count;
    let stop = (exit.edge_idx + 1) % count;
    while idx != stop {
        append_point(&mut result, points[idx]);
        idx = (idx + 1) % count;
    }
    append_point(&mut result, exit.point);
    append_point(&mut result, b);
    result
}

fn make_backward_detour(
    a: Point,
    b: Point,
    contour: &Polygon,
    entry: &SegmentIntersection,
    exit: &SegmentIntersection,
) -> Vec<Point> {
    let points = contour.points();
    let count = points.len();
    let last_vertex = (exit.edge_idx + 1) % count;
    let mut result = Vec::new();
    append_point(&mut result, a);
    append_point(&mut result, entry.point);
    let mut idx = entry.edge_idx;
    loop {
        append_point(&mut result, points[idx]);
        if idx == last_vertex {
            break;
        }
        idx = if idx == 0 { count - 1 } else { idx - 1 };
    }
    append_point(&mut result, exit.point);
    append_point(&mut result, b);
    result
}

fn polyline_length(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x() - pair[0].x()) as f64;
            let dy = (pair[1].y() - pair[0].y()) as f64;
            dx.hypot(dy)
        })
        .sum()
}

pub(super) fn polyline_intersects_obstacles(
    points: &[Point],
    obstacles: &[ExPolygon],
    epsilon: f64,
) -> bool {
    points.windows(2).any(|pair| {
        predicate::segment_enters_expolygons_interior(pair[0], pair[1], obstacles, epsilon)
    })
}

pub(super) fn first_intersected_obstacle(
    a: Point,
    b: Point,
    obstacles: &[ExPolygon],
    epsilon: f64,
) -> Option<usize> {
    let mut best_idx = None;
    let mut best_t = f64::INFINITY;
    for (idx, obstacle) in obstacles.iter().enumerate() {
        let single = std::slice::from_ref(obstacle);
        if let Some(t) = predicate::first_interior_param_for_segment(a, b, single, epsilon)
            && t < best_t
        {
            best_t = t;
            best_idx = Some(idx);
        }
    }
    best_idx
}

pub(super) struct DetourContext<'a> {
    pub(super) obstacles: &'a [ExPolygon],
    pub(super) valid_bed: &'a [ExPolygon],
    pub(super) allow_start_outside: bool,
    pub(super) allow_end_outside: bool,
    pub(super) epsilon: f64,
}

pub(super) fn detour_around_obstacle(
    a: Point,
    b: Point,
    obstacle: &ExPolygon,
    context: &DetourContext<'_>,
) -> Option<Vec<Point>> {
    let DetourContext {
        obstacles,
        valid_bed,
        allow_start_outside,
        allow_end_outside,
        epsilon,
    } = context;
    let intersections = contour_intersections(a, b, obstacle.contour());
    if intersections.len() < 2 {
        return None;
    }
    let entry = &intersections[0];
    let exit = &intersections[intersections.len() - 1];
    let forward = make_forward_detour(a, b, obstacle.contour(), entry, exit);
    let backward = make_backward_detour(a, b, obstacle.contour(), entry, exit);
    let forward_bed_valid = predicate::routed_polyline_inside_bed(
        &forward,
        valid_bed,
        *allow_start_outside,
        *allow_end_outside,
    );
    let backward_bed_valid = predicate::routed_polyline_inside_bed(
        &backward,
        valid_bed,
        *allow_start_outside,
        *allow_end_outside,
    );
    let forward_clear =
        forward_bed_valid && !polyline_intersects_obstacles(&forward, obstacles, *epsilon);
    let backward_clear =
        backward_bed_valid && !polyline_intersects_obstacles(&backward, obstacles, *epsilon);
    if forward_clear || backward_clear {
        if forward_clear && !backward_clear {
            return Some(forward);
        }
        if !forward_clear && backward_clear {
            return Some(backward);
        }
        return Some(if polyline_length(&forward) <= polyline_length(&backward) {
            forward
        } else {
            backward
        });
    }
    if !forward_bed_valid && !backward_bed_valid {
        return None;
    }
    if forward_bed_valid && !backward_bed_valid {
        return Some(forward);
    }
    if !forward_bed_valid && backward_bed_valid {
        return Some(backward);
    }
    Some(if polyline_length(&forward) <= polyline_length(&backward) {
        forward
    } else {
        backward
    })
}

pub(super) fn replace_segment(
    path: &[Point],
    segment_idx: usize,
    replacement: &[Point],
) -> Vec<Point> {
    let mut points = Vec::with_capacity(path.len() + replacement.len());
    for &point in &path[..segment_idx] {
        append_point(&mut points, point);
    }
    for &point in replacement {
        append_point(&mut points, point);
    }
    for &point in &path[segment_idx + 2..] {
        append_point(&mut points, point);
    }
    points
}

pub(super) fn simplify_path(
    path: &[Point],
    obstacles: &[ExPolygon],
    valid_bed: &[ExPolygon],
    epsilon: f64,
) -> Vec<Point> {
    if path.len() <= 2 {
        return path.to_vec();
    }
    let mut simplified = Vec::with_capacity(path.len());
    append_point(&mut simplified, path[0]);
    let mut current = 0;
    while current + 1 < path.len() {
        let mut next = path.len() - 1;
        while next > current + 1 {
            if predicate::segment_inside_bed(path[current], path[next], valid_bed)
                && !predicate::segment_enters_expolygons_interior(
                    path[current],
                    path[next],
                    obstacles,
                    epsilon,
                )
            {
                break;
            }
            next -= 1;
        }
        append_point(&mut simplified, path[next]);
        current = next;
    }
    simplified
}
