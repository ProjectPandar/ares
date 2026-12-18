mod circle;
mod retained;
mod simplify;

use circle::fit_circle;
pub(super) use retained::{clip_end as clip_fitting_end, from_fitting_into};
pub(in crate::project_slice) use simplify::{simplify_linear_points, simplify_points};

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
    center: Point,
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
    points: &[Point],
    approximate_length: f64,
    tolerance: f64,
    units_per_mm: f64,
) -> Option<ArcSegment> {
    let (center, radius) = fit_circle(points, tolerance, units_per_mm)?;
    let start = points[0];
    let end = points[points.len() - 1];
    let middle = points[((points.len() - 2) / 2) + 1];
    let start_angle = polar(center, start);
    let middle_angle = polar(center, middle);
    let end_angle = polar(center, end);
    let (mut clockwise, mut angle) = arc_direction(start_angle, middle_angle, end_angle)?;
    let mut length = radius * angle;
    if relative_difference(length, approximate_length) >= 0.05 {
        angle = std::f64::consts::TAU - angle;
        length = radius * angle;
        if relative_difference(length, approximate_length) >= 0.05 {
            return None;
        }
        clockwise = !clockwise;
    }
    if !points_within_arc(
        points,
        ArcSlice {
            center,
            radius,
            start_angle,
            end_angle,
            clockwise,
        },
    ) {
        return None;
    }
    Some(ArcSegment {
        start,
        end,
        center,
        radius,
        length,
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
            Some((true, start + std::f64::consts::TAU - end))
        } else {
            None
        }
    } else if start > end {
        if (start < middle && middle < std::f64::consts::TAU) || (0.0 < middle && middle < end) {
            Some((false, end + std::f64::consts::TAU - start))
        } else if end < middle && middle < start {
            Some((true, start - end))
        } else {
            None
        }
    } else {
        None
    }
}

fn points_within_arc(points: &[Point], arc: ArcSlice) -> bool {
    let mut previous = arc.start_angle;
    let crosses_zero = if arc.clockwise {
        arc.start_angle < arc.end_angle
    } else {
        arc.start_angle > arc.end_angle
    };
    let mut crossed_zero = false;
    let start_direction = (
        (points[0].x - arc.center.x) / arc.radius,
        (points[0].y - arc.center.y) / arc.radius,
    );
    let end = points[points.len() - 1];
    let end_direction = (
        (end.x - arc.center.x) / arc.radius,
        (end.y - arc.center.y) / arc.radius,
    );
    for index in points.len() - 2..points.len() {
        let angle = if index + 1 == points.len() {
            arc.end_angle
        } else {
            polar(arc.center, points[index])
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
            ))
            || (index + 1 != points.len()
                && ray_intersects_segment(
                    arc.center,
                    end_direction,
                    points[index - 1],
                    points[index],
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

fn ray_intersects_segment(origin: Point, direction: (f64, f64), a: Point, b: Point) -> bool {
    let v1 = (origin.x - a.x, origin.y - a.y);
    let v2 = (b.x - a.x, b.y - a.y);
    let v3 = (-direction.1, direction.0);
    let dot = v2.0 * v3.0 + v2.1 * v3.1;
    if dot.abs() < 0.0001 {
        return false;
    }
    let t1 = (v2.0 * v1.1 - v2.1 * v1.0) / dot;
    let t2 = (v1.0 * v3.0 + v1.1 * v3.1) / dot;
    t1 >= 0.0 && (0.0..=1.0).contains(&t2)
}

fn relative_difference(left: f64, right: f64) -> f64 {
    ((left - right) / right).abs()
}

fn polar(center: Point, point: Point) -> f64 {
    (point.y - center.y)
        .atan2(point.x - center.x)
        .rem_euclid(std::f64::consts::TAU)
}

fn distance(left: Point, right: Point) -> f64 {
    (left.x - right.x).hypot(left.y - right.y)
}
