//! `CornerSmoother` streaming state and scaled polyline and polygon adapters.

mod curve;
mod shapes;
mod vector;

use std::convert::Infallible;

use crate::geometry::{Point, Polygon, Polyline};
use vector::V;

const EPSILON: f64 = 1.0e-4;
const MIN_CORNER_TOLERANCE: f64 = 0.005;

pub(crate) fn corner_smoothing_tolerance(resolution: f64) -> f64 {
    MIN_CORNER_TOLERANCE.max(resolution)
}

#[derive(Clone, Copy)]
pub(super) struct CornerSmoothing {
    pub(super) factor: f64,
    pub(super) tolerance: f64,
}

pub(super) fn sanitize_factor(factor: f64) -> f64 {
    if factor.is_finite() {
        factor.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `FillCornerSmoothing.hpp::CornerSmoother`. A zero cap leaves reach unlimited.
pub(super) struct CornerSmoother<'a> {
    ratio: f64,
    tolerance: f64,
    max_distance: f64,
    filter: Option<&'a dyn Fn([f64; 2], [f64; 2]) -> bool>,
    window: [V; 3],
    held: usize,
    corner_points: Vec<V>,
}

impl CornerSmoother<'_> {
    pub(super) fn new(smoothing: CornerSmoothing) -> Self {
        Self {
            ratio: 0.5 * sanitize_factor(smoothing.factor),
            tolerance: smoothing.tolerance,
            max_distance: 0.0,
            filter: None,
            window: [V(0.0, 0.0); 3],
            held: 0,
            corner_points: Vec::new(),
        }
    }

    pub(super) fn push<E>(
        &mut self,
        [x, y]: [f64; 2],
        emit: &mut impl FnMut([f64; 2]) -> Result<(), E>,
    ) -> Result<(), E> {
        let point = V(x, y);
        if self.held == 0 {
            emit([x, y])?;
            self.window[self.held] = point;
            self.held += 1;
        } else if self.held > 1
            && straight(
                self.window[self.held - 2],
                self.window[self.held - 1],
                point,
            )
        {
            self.window[self.held - 1] = point;
        } else if self.held < 3 {
            self.window[self.held] = point;
            self.held += 1;
        } else {
            self.emit_corner(emit)?;
            self.window[0] = self.window[1];
            self.window[1] = self.window[2];
            self.window[2] = point;
        }
        Ok(())
    }

    pub(super) fn flush<E>(
        &mut self,
        emit: &mut impl FnMut([f64; 2]) -> Result<(), E>,
    ) -> Result<(), E> {
        if self.held > 2 {
            self.emit_corner(emit)?;
        }
        if self.held > 1 {
            let V(x, y) = self.window[self.held - 1];
            emit([x, y])?;
        }
        self.held = 0;
        Ok(())
    }

    fn round_corner(&mut self) {
        self.corner_points.clear();
        let [previous, corner, next] = self.window;
        let output = &mut self.corner_points;
        let incoming = corner - previous;
        let outgoing = next - corner;
        let incoming_length = incoming.norm();
        let outgoing_length = outgoing.norm();
        if incoming_length < EPSILON || outgoing_length < EPSILON {
            output.push(corner);
            return;
        }
        let incoming = incoming / incoming_length;
        let outgoing = outgoing / outgoing_length;
        let cross = incoming.cross(outgoing);
        let cosine = (incoming.dot(outgoing) * 1e12).round() * 1e-12;
        if cross.abs() < EPSILON || cosine < -0.9 {
            output.push(corner);
            return;
        }
        let mut reach = self.ratio * incoming_length.min(outgoing_length);
        if self.max_distance > 0.0 {
            reach = reach.min(self.max_distance);
        }
        let rounded = shapes::vertices(reach, cosine, self.tolerance, |vertices| {
            if self.filter.is_some_and(|filter| {
                let V(x0, y0) = corner - incoming * reach;
                let V(x1, y1) = corner + outgoing * reach;
                !filter([x0, y0], [x1, y1])
            }) {
                return false;
            }
            for vertex in vertices {
                output.push(corner + (incoming * vertex.0 + outgoing * vertex.1) * reach);
            }
            true
        });
        if !rounded {
            output.push(corner);
        }
    }

    fn emit_corner<E>(
        &mut self,
        emit: &mut impl FnMut([f64; 2]) -> Result<(), E>,
    ) -> Result<(), E> {
        self.round_corner();
        for &V(x, y) in &self.corner_points {
            emit([x, y])?;
        }
        Ok(())
    }
}

pub(super) fn smooth(polyline: &mut Polyline, factor: f64, tolerance: f64) {
    smooth_polylines(std::slice::from_mut(polyline), factor, tolerance, 0.0);
}

pub(crate) fn smooth_polylines(
    lines: &mut [Polyline],
    factor: f64,
    tolerance: f64,
    max_distance: f64,
) {
    let mut smoother = CornerSmoother::new(CornerSmoothing { factor, tolerance });
    if smoother.ratio <= 0.0 {
        return;
    }
    smoother.max_distance = max_distance;
    for line in lines {
        if line.points().len() >= 3 {
            *line = Polyline::new(smooth_corners(line.points(), false, &mut smoother));
        }
    }
}

pub(super) fn smooth_polygons(
    polygons: &mut [Polygon],
    smoothing: CornerSmoothing,
    max_distance: f64,
    filter: &impl Fn([f64; 2], [f64; 2]) -> bool,
) {
    let mut smoother = CornerSmoother::new(smoothing);
    if smoother.ratio <= 0.0 {
        return;
    }
    smoother.max_distance = max_distance;
    smoother.filter = Some(filter);
    for polygon in polygons {
        if polygon.points().len() >= 3 {
            *polygon = Polygon::new(smooth_corners(polygon.points(), true, &mut smoother));
        }
    }
}

fn smooth_corners(
    points: &[Point],
    polygon: bool,
    smoother: &mut CornerSmoother<'_>,
) -> Vec<Point> {
    let mut skip = polygon;
    let mut output = Vec::with_capacity(2 * points.len());
    let mut emit = |[x, y]: [f64; 2]| -> Result<(), Infallible> {
        if skip {
            skip = false;
            return Ok(());
        }
        output.push(Point::new(
            (x + 0.5).floor() as i64,
            (y + 0.5).floor() as i64,
        ));
        Ok(())
    };
    // FillCornerSmoothing.cpp:253–281 wraps both ends to round the first and last corners.
    let before = polygon.then(|| &points[points.len() - 1]);
    let after = polygon.then(|| &points[0]);
    for point in before.into_iter().chain(points).chain(after) {
        let Ok(()) = smoother.push([point.x() as f64, point.y() as f64], &mut emit);
    }
    let Ok(()) = smoother.flush(&mut emit);
    if polygon {
        output.pop();
    }
    output.dedup();
    if polygon && output.len() > 1 && output.first() == output.last() {
        output.pop();
    }
    output
}

fn straight(previous: V, vertex: V, next: V) -> bool {
    let incoming = vertex - previous;
    let outgoing = next - vertex;
    let incoming_length = incoming.norm();
    let outgoing_length = outgoing.norm();
    if incoming_length < EPSILON || outgoing_length < EPSILON {
        return true;
    }
    let incoming = incoming / incoming_length;
    let outgoing = outgoing / outgoing_length;
    incoming.dot(outgoing) > 0.0 && incoming.cross(outgoing).abs() < EPSILON
}
