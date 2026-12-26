use std::cell::RefCell;

use super::{ArcSegment, EPSILON, Point, scaled_distance, try_arc};
use crate::project_slice::perimeters::classic::materialize::{FittedArc, FittedMove};

#[derive(Clone, Copy)]
struct FittedRange {
    start: usize,
    end: usize,
    arc: Option<ArcSegment>,
}

struct SimplifyScratch {
    converted: Vec<Point>,
    arc_scaled: Vec<[i64; 2]>,
    ranges: Vec<FittedRange>,
    simplified: Vec<Point>,
    dp_part: Vec<Point>,
    dp_scaled: Vec<[i64; 2]>,
    dp_endpoints: Vec<usize>,
}

impl SimplifyScratch {
    const fn new() -> Self {
        Self {
            converted: Vec::new(),
            arc_scaled: Vec::new(),
            ranges: Vec::new(),
            simplified: Vec::new(),
            dp_part: Vec::new(),
            dp_scaled: Vec::new(),
            dp_endpoints: Vec::new(),
        }
    }
}

thread_local! {
    static SCRATCH: RefCell<SimplifyScratch> = const { RefCell::new(SimplifyScratch::new()) };
}

struct DpBuffers<'a> {
    scaled: &'a mut Vec<[i64; 2]>,
    endpoints: &'a mut Vec<usize>,
    result: &'a mut Vec<Point>,
}

pub(in crate::project_slice) fn simplify_linear_points(
    points: &mut Vec<(f64, f64)>,
    tolerance: f64,
    units_per_mm: f64,
) {
    SCRATCH.with_borrow_mut(|scratch| {
        scratch.converted.clear();
        scratch
            .converted
            .extend(points.iter().map(|&(x, y)| Point { x, y }));
        douglas_peucker_into(
            &scratch.converted,
            tolerance,
            units_per_mm,
            DpBuffers {
                scaled: &mut scratch.dp_scaled,
                endpoints: &mut scratch.dp_endpoints,
                result: &mut scratch.dp_part,
            },
        );
        points.clear();
        points.extend(scratch.dp_part.iter().map(|point| (point.x, point.y)));
    });
}

pub(in crate::project_slice) fn simplify_points(
    points: &mut Vec<(f64, f64)>,
    tolerance: f64,
    units_per_mm: f64,
) -> Vec<FittedMove> {
    SCRATCH.with_borrow_mut(|scratch| {
        scratch.converted.clear();
        scratch
            .converted
            .extend(points.iter().map(|&(x, y)| Point { x, y }));
        if scratch.converted.len() < 2 {
            return Vec::new();
        }
        let scaled_tolerance = tolerance * units_per_mm;
        if scaled_tolerance.abs() > EPSILON * units_per_mm {
            scratch.arc_scaled.clear();
            scratch.arc_scaled.extend(
                scratch
                    .converted
                    .iter()
                    .map(|&point| scaled_coordinates(point, units_per_mm)),
            );
            fit_ranges_into(
                &scratch.arc_scaled,
                scaled_tolerance,
                units_per_mm,
                &mut scratch.ranges,
            );
        } else {
            scratch.ranges.clear();
            scratch.ranges.push(FittedRange {
                start: 0,
                end: scratch.converted.len() - 1,
                arc: None,
            });
        }
        scratch.simplified.clear();
        scratch.simplified.push(scratch.converted[0]);
        let mut fitting = Vec::with_capacity(scratch.ranges.len());
        for index in 0..scratch.ranges.len() {
            let range = scratch.ranges[index];
            douglas_peucker_into(
                &scratch.converted[range.start..=range.end],
                tolerance,
                units_per_mm,
                DpBuffers {
                    scaled: &mut scratch.dp_scaled,
                    endpoints: &mut scratch.dp_endpoints,
                    result: &mut scratch.dp_part,
                },
            );
            let start = scratch.simplified.len() - 1;
            scratch.simplified.extend_from_slice(&scratch.dp_part[1..]);
            fitting.push(FittedMove {
                start,
                end: scratch.simplified.len() - 1,
                arc: range.arc.map(|arc| FittedArc {
                    center: (arc.center.x, arc.center.y),
                    radius: arc.radius,
                    length: arc.length,
                    clockwise: arc.clockwise,
                }),
            });
        }
        points.clear();
        points.extend(scratch.simplified.iter().map(|point| (point.x, point.y)));
        fitting
    })
}

fn fit_ranges_into(
    points: &[[i64; 2]],
    scaled_tolerance: f64,
    units_per_mm: f64,
    ranges: &mut Vec<FittedRange>,
) {
    ranges.clear();
    if points.len() < 3 {
        ranges.push(FittedRange {
            start: 0,
            end: points.len() - 1,
            arc: None,
        });
        return;
    }
    let mut front = 0;
    let mut last_arc = None;
    let mut approximate_length = 0.0 + scaled_distance(points[0], points[1]);
    for back in 2..points.len() {
        let step_distance = scaled_distance(points[back - 1], points[back]);
        approximate_length += step_distance;
        if let Some(arc) = try_arc(
            &points[front..=back],
            approximate_length,
            scaled_tolerance,
            units_per_mm,
        ) {
            last_arc = Some(arc);
            if back + 1 == points.len() {
                ranges.push(FittedRange {
                    start: front,
                    end: back,
                    arc: Some(arc),
                });
                front = back;
            }
        } else {
            if back - front > 2 {
                // Invariant: the loop only shrinks `back` after an arc fit
                // succeeded on the previous span, so `last_arc` is always
                // populated on this branch.
                ranges.push(FittedRange {
                    start: front,
                    end: back - 1,
                    arc: Some(last_arc.expect("the preceding point span fitted as an arc")),
                });
            } else {
                append_linear_range(ranges, front, front + 1);
            }
            front = back - 1;
            last_arc = None;
            approximate_length = 0.0 + step_distance;
        }
    }
    if front + 1 < points.len() {
        append_linear_range(ranges, front, points.len() - 1);
    }
}

fn append_linear_range(ranges: &mut Vec<FittedRange>, start: usize, end: usize) {
    if let Some(last) = ranges.last_mut()
        && last.arc.is_none()
    {
        last.end = end;
    } else {
        ranges.push(FittedRange {
            start,
            end,
            arc: None,
        });
    }
}

fn douglas_peucker_into(
    points: &[Point],
    tolerance: f64,
    units_per_mm: f64,
    buffers: DpBuffers<'_>,
) {
    let DpBuffers {
        scaled,
        endpoints,
        result,
    } = buffers;
    result.clear();
    let Some(&first) = points.first() else {
        return;
    };
    result.push(first);
    if points.len() == 1 {
        return;
    }

    scaled.clear();
    scaled.extend(points.iter().map(|&p| scaled_coordinates(p, units_per_mm)));

    let tolerance_squared = (tolerance * units_per_mm).powi(2);
    let mut anchor = 0;
    let mut floater = points.len() - 1;
    endpoints.clear();
    endpoints.push(floater);
    loop {
        let (maximum, farthest) = farthest_in_span(scaled, anchor, floater);
        if maximum <= tolerance_squared {
            result.push(points[floater]);
            anchor = floater;
            endpoints.pop();
            let Some(&next) = endpoints.last() else {
                break;
            };
            floater = next;
        } else {
            floater = farthest;
            endpoints.push(floater);
        }
    }
}

#[inline]
fn farthest_in_span(scaled: &[[i64; 2]], anchor: usize, floater: usize) -> (f64, usize) {
    let mut maximum = 0.0;
    let mut farthest = anchor;
    if anchor + 1 >= floater {
        return (maximum, farthest);
    }
    let [start_x, start_y] = scaled[anchor];
    let [end_x, end_y] = scaled[floater];
    let vector_x = (end_x - start_x) as f64;
    let vector_y = (end_y - start_y) as f64;
    let length_squared = vector_x * vector_x + vector_y * vector_y;
    if length_squared == 0.0 {
        for (offset, &[px, py]) in scaled[anchor + 1..floater].iter().enumerate() {
            let point_x = (px - start_x) as f64;
            let point_y = (py - start_y) as f64;
            let distance = point_x * point_x + point_y * point_y;
            if distance > maximum {
                maximum = distance;
                farthest = anchor + 1 + offset;
            }
        }
        return (maximum, farthest);
    }
    let start_x_f64 = start_x as f64;
    let start_y_f64 = start_y as f64;
    let end_x_f64 = end_x as f64;
    let end_y_f64 = end_y as f64;
    for (offset, &[px, py]) in scaled[anchor + 1..floater].iter().enumerate() {
        let point_x = (px - start_x) as f64;
        let point_y = (py - start_y) as f64;
        let projection = (point_x * vector_x + point_y * vector_y) / length_squared;
        let distance = if projection <= 0.0 {
            point_x * point_x + point_y * point_y
        } else if projection >= 1.0 {
            let point_x = (point_x + start_x_f64) - end_x_f64;
            let point_y = (point_y + start_y_f64) - end_y_f64;
            point_x * point_x + point_y * point_y
        } else {
            let distance_x = projection * vector_x - point_x;
            let distance_y = projection * vector_y - point_y;
            distance_x * distance_x + distance_y * distance_y
        };
        if distance > maximum {
            maximum = distance;
            farthest = anchor + 1 + offset;
        }
    }
    (maximum, farthest)
}

#[inline]
fn scaled_coordinates(point: Point, units_per_mm: f64) -> [i64; 2] {
    [
        (point.x * units_per_mm).round() as i64,
        (point.y * units_per_mm).round() as i64,
    ]
}
