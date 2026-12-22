//! `TimelapsePosPicker.cpp:371–500`: safe-area boundary candidate selection.

use crate::geometry::{self, ClipperError, CoordinateScale, ExPolygon, Point, Polygon, Polyline};

const MAX_CANDIDATES: usize = 5;
const CAMERA_WEIGHT: f64 = 1.0 / 3.0;

#[derive(Clone, Copy)]
struct Scored {
    penalty: f64,
    point: Point,
}

#[derive(Clone, Copy)]
pub(super) struct Scoring {
    current: Point,
    target: Option<Point>,
}

impl Scoring {
    pub(super) fn new(current: Point, target: Option<Point>) -> Self {
        Self { current, target }
    }
}

// libstdc++ `priority_queue<CandidatePoint>` compares only `dist` with `<`.
fn less(left: &Scored, right: &Scored) -> bool {
    left.penalty < right.penalty
}

fn sift_up(heap: &mut [Scored], mut hole: usize, top: usize, value: Scored) {
    while hole > top {
        let parent = (hole - 1) / 2;
        if !less(&heap[parent], &value) {
            break;
        }
        heap[hole] = heap[parent];
        hole = parent;
    }
    heap[hole] = value;
}

fn adjust_heap(heap: &mut [Scored], mut hole: usize, len: usize, value: Scored) {
    let top = hole;
    let mut second_child = hole;
    while second_child < len.saturating_sub(1) / 2 {
        second_child = 2 * (second_child + 1);
        if less(&heap[second_child], &heap[second_child - 1]) {
            second_child -= 1;
        }
        heap[hole] = heap[second_child];
        hole = second_child;
    }
    if len & 1 == 0 && second_child == len.saturating_sub(2) / 2 {
        second_child = 2 * (second_child + 1);
        heap[hole] = heap[second_child - 1];
        hole = second_child - 1;
    }
    sift_up(heap, hole, top, value);
}

fn push_scored(heap: &mut Vec<Scored>, value: Scored) {
    let hole = heap.len();
    heap.push(value);
    sift_up(heap, hole, 0, value);
}

fn pop_scored(heap: &mut Vec<Scored>) -> Option<Scored> {
    let first = heap.first().copied()?;
    let last = heap.pop()?;
    if !heap.is_empty() {
        heap[0] = last;
        let len = heap.len();
        adjust_heap(heap, 0, len, last);
    }
    Some(first)
}

fn contains(area: &ExPolygon, point: Point) -> bool {
    area.contour().contains(&point) && !area.holes().iter().any(|hole| hole.contains(&point))
}

fn penalty(current: Point, candidate: Point, target: Option<Point>) -> f64 {
    if let Some(target) = target {
        return ((target.x() - candidate.x()).abs() + (target.y() - candidate.y()).abs()) as f64;
    }
    ((current.x() - candidate.x()).abs() + (current.y() - candidate.y()).abs()) as f64
        - ((candidate.x().abs() + candidate.y().abs()) as f64) * CAMERA_WEIGHT
}

fn push(heap: &mut Vec<Scored>, scored: Scored) {
    push_scored(heap, scored);
    if heap.len() > MAX_CANDIDATES {
        pop_scored(heap);
    }
}

fn consider_segment(
    heap: &mut Vec<Scored>,
    start: Point,
    end: Point,
    scoring: Scoring,
    segment: f64,
) {
    let delta_x = end.x() - start.x();
    let delta_y = end.y() - start.y();
    let length = (delta_x.abs() + delta_y.abs()) as f64;
    if length < segment {
        push(
            heap,
            Scored {
                penalty: penalty(scoring.current, start, scoring.target),
                point: start,
            },
        );
        return;
    }
    let steps = (length / segment) as i64;
    let step_x = (delta_x as f64 * segment / length) as i64;
    let step_y = (delta_y as f64 * segment / length) as i64;
    let mut best = Scored {
        penalty: f64::MAX,
        point: Point::new(0, 0),
    };
    for step in 0..=steps {
        let candidate = Point::new(start.x() + step_x * step, start.y() + step_y * step);
        let value = penalty(scoring.current, candidate, scoring.target);
        if value < best.penalty {
            best = Scored {
                penalty: value,
                point: candidate,
            };
        }
    }
    push(heap, best);
}

fn consider_ring(heap: &mut Vec<Scored>, ring: &Polygon, scoring: Scoring, segment: f64) {
    let points = ring.points();
    for index in 0..points.len() {
        let start = points[index];
        let end = points[(index + 1) % points.len()];
        consider_segment(heap, start, end, scoring, segment);
    }
}

fn collision_polygons(areas: &[ExPolygon]) -> Vec<Polygon> {
    let mut polygons = Vec::new();
    for area in areas {
        polygons.push(area.contour().clone());
        polygons.extend(area.holes().iter().cloned());
    }
    polygons
}

/// Returns the best scaled candidate point; the zero point is
/// `DefaultTimelapsePos` when no safe area is usable.
pub(super) fn pick_pos_internal(
    scoring: Scoring,
    safe_areas: &[ExPolygon],
    path_collision_area: &[ExPolygon],
    detect_path_collision: bool,
    scale: CoordinateScale,
) -> Result<Point, ClipperError> {
    if safe_areas
        .iter()
        .any(|area| contains(area, scoring.current))
    {
        return Ok(scoring.current);
    }
    if safe_areas.is_empty() {
        return Ok(Point::new(0, 0));
    }
    let segment = super::scale_value(5.0, scale);
    let mut heap = Vec::new();
    for area in safe_areas {
        consider_ring(&mut heap, area.contour(), scoring, segment);
        for hole in area.holes() {
            consider_ring(&mut heap, hole, scoring, segment);
        }
    }
    let mut candidates = Vec::with_capacity(heap.len());
    while let Some(scored) = pop_scored(&mut heap) {
        candidates.push(scored);
    }
    candidates.reverse();
    if !detect_path_collision {
        return Ok(candidates
            .first()
            .map_or_else(|| Point::new(0, 0), |candidate| candidate.point));
    }
    let clip = collision_polygons(path_collision_area);
    for candidate in candidates {
        let path = Polyline::new(vec![scoring.current, candidate.point]);
        if geometry::intersection_open_polylines(std::slice::from_ref(&path), &clip)?.is_empty() {
            return Ok(candidate.point);
        }
    }
    Ok(Point::new(0, 0))
}
