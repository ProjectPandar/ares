mod circle;
mod retained;
mod simplify;

use circle::{fit_circle, scaled_distance};
pub(super) use retained::{clip_end as clip_fitting_end, from_fitting_into};
pub(in crate::project_slice) use simplify::{simplify_linear_points, simplify_points};

const EPSILON: f64 = 1.0e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::project_slice::gcode_emit) struct Point {
    pub(super) x: f64,
    pub(super) y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ArcSegment {
    pub(super) start: Point,
    pub(super) end: Point,
    pub(super) center: Point,
    pub(super) radius: f64,
    pub(super) length: f64,
    pub(super) clockwise: bool,
}

#[derive(Clone, Copy)]
struct ArcSlice {
    center: [i64; 2],
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    clockwise: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Segment {
    Line { end: Point, length: f64 },
    Arc(ArcSegment),
}

fn append_line(segments: &mut Vec<Segment>, start: Point, end: Point) {
    segments.push(Segment::Line {
        end,
        length: distance(start, end),
    });
}

fn try_arc(
    points: &[[i64; 2]],
    approximate_length: f64,
    scaled_tolerance: f64,
    units_per_mm: f64,
) -> Option<ArcSegment> {
    let (center, radius) = fit_circle(points, scaled_tolerance, units_per_mm)?;
    let start = points[0];
    let end = points[points.len() - 1];
    let middle = points[((points.len() - 2) / 2) + 1];
    let start_angle = polar_scaled(center, start);
    let middle_angle = polar_scaled(center, middle);
    let end_angle = polar_scaled(center, end);
    let (mut clockwise, angle) = arc_direction(start_angle, middle_angle, end_angle)?;
    if angle.abs() < EPSILON {
        return None;
    }
    let mut length = radius * angle;
    if relative_difference(length, approximate_length) >= 0.05 {
        let test_radians = (angle - std::f64::consts::TAU).abs();
        length = radius * test_radians;
        if relative_difference(length, approximate_length) >= 0.05 {
            return None;
        }
        clockwise = !clockwise;
    }
    let scaled_epsilon = EPSILON * units_per_mm;
    if !points_within_arc(
        points,
        ArcSlice {
            center,
            radius,
            start_angle,
            end_angle,
            clockwise,
        },
        scaled_epsilon,
    ) {
        return None;
    }
    let inv_scale = 1.0 / units_per_mm;
    Some(ArcSegment {
        start: unscale_point(start, inv_scale),
        end: unscale_point(end, inv_scale),
        center: unscale_point(center, inv_scale),
        radius: radius * inv_scale,
        length: length * inv_scale,
        clockwise,
    })
}

fn arc_direction(start: f64, middle: f64, end: f64) -> Option<(bool, f64)> {
    if end > start {
        if start < middle && middle < end {
            Some((false, end - start))
        } else if (0.0 <= middle && middle < start)
            || (end < middle && middle < std::f64::consts::TAU)
        {
            Some((true, start + (std::f64::consts::TAU - end)))
        } else {
            None
        }
    } else if start > end {
        if (start < middle && middle < std::f64::consts::TAU) || (0.0 < middle && middle < end) {
            Some((false, end + (std::f64::consts::TAU - start)))
        } else if end < middle && middle < start {
            Some((true, start - end))
        } else {
            None
        }
    } else {
        None
    }
}

fn points_within_arc(points: &[[i64; 2]], arc: ArcSlice, scaled_epsilon: f64) -> bool {
    let mut previous = arc.start_angle;
    let crosses_zero = if arc.clockwise {
        arc.start_angle < arc.end_angle
    } else {
        arc.start_angle > arc.end_angle
    };
    let mut crossed_zero = false;
    let start_direction = (
        (points[0][0] - arc.center[0]) as f64 / arc.radius,
        (points[0][1] - arc.center[1]) as f64 / arc.radius,
    );
    let end = points[points.len() - 1];
    let end_direction = (
        (end[0] - arc.center[0]) as f64 / arc.radius,
        (end[1] - arc.center[1]) as f64 / arc.radius,
    );
    for index in points.len() - 2..points.len() {
        let angle = if index + 1 == points.len() {
            arc.end_angle
        } else {
            polar_scaled(arc.center, points[index])
        };
        if index + 1 < points.len() && !angle_within_arc(angle, arc, crosses_zero) {
            return false;
        }
        if !advance_polar(
            previous,
            angle,
            arc.clockwise,
            crosses_zero,
            &mut crossed_zero,
        ) {
            return false;
        }
        if (index != 1
            && ray_intersects_segment(
                arc.center,
                start_direction,
                points[index - 1],
                points[index],
                scaled_epsilon,
            ))
            || (index + 1 != points.len()
                && ray_intersects_segment(
                    arc.center,
                    end_direction,
                    points[index - 1],
                    points[index],
                    scaled_epsilon,
                ))
        {
            return false;
        }
        previous = angle;
    }
    crosses_zero == crossed_zero
}

fn angle_within_arc(angle: f64, arc: ArcSlice, crosses_zero: bool) -> bool {
    if arc.clockwise {
        if crosses_zero {
            angle < arc.start_angle || angle > arc.end_angle
        } else {
            arc.start_angle > angle && angle > arc.end_angle
        }
    } else if crosses_zero {
        angle > arc.start_angle || angle < arc.end_angle
    } else {
        arc.start_angle < angle && angle < arc.end_angle
    }
}

fn advance_polar(
    previous: f64,
    angle: f64,
    clockwise: bool,
    crosses_zero: bool,
    crossed_zero: &mut bool,
) -> bool {
    let wraps = if clockwise {
        previous < angle
    } else {
        previous > angle
    };
    if !wraps {
        return true;
    }
    if !crosses_zero || *crossed_zero {
        return false;
    }
    *crossed_zero = true;
    true
}

fn ray_intersects_segment(
    origin: [i64; 2],
    direction: (f64, f64),
    a: [i64; 2],
    b: [i64; 2],
    scaled_epsilon: f64,
) -> bool {
    let v1 = ((origin[0] - a[0]) as f64, (origin[1] - a[1]) as f64);
    let v2 = ((b[0] - a[0]) as f64, (b[1] - a[1]) as f64);
    let v3 = (-direction.1, direction.0);
    let dot = v2.0 * v3.0 + v2.1 * v3.1;
    if dot.abs() < scaled_epsilon {
        return false;
    }
    let t1 = (v2.0 * v1.1 - v2.1 * v1.0) / dot;
    let t2 = (v1.0 * v3.0 + v1.1 * v3.1) / dot;
    t1 >= 0.0 && (0.0..=1.0).contains(&t2)
}

fn relative_difference(left: f64, right: f64) -> f64 {
    ((left - right) / right).abs()
}

fn polar_scaled(center: [i64; 2], point: [i64; 2]) -> f64 {
    let mut radians = ((point[1] - center[1]) as f64).atan2((point[0] - center[0]) as f64);
    if radians < 0.0 {
        radians += std::f64::consts::TAU;
    }
    radians
}

#[inline]
fn unscale_point(point: [i64; 2], inv_scale: f64) -> Point {
    Point {
        x: point[0] as f64 * inv_scale,
        y: point[1] as f64 * inv_scale,
    }
}

fn distance(left: Point, right: Point) -> f64 {
    (left.x - right.x).hypot(left.y - right.y)
}
