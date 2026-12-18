//! Perimeter polyline annotation for curled-extrusion estimation
//! (`estimate_points_properties<true, true, false, false>`,
//! `ExtrusionProcessor.hpp:36-215`).

use crate::geometry::FloatLineDistanceTree;

const EPSILON: f64 = 1e-4;
const STRADDLE_SQUARED_LIMIT: f32 = 1e-7;
const MAX_LINE_LENGTH: f64 = 16.0;

/// `estimate_points_properties<true, true, false, false>` at
/// `boundary_offset = 0`: intersection points where consecutive distances
/// straddle `EPSILON` (crossing the previous layer's lines, `hpp:106-121`),
/// then the `bridge_distance` 16 mm segmentation pass (`hpp:189-215`); both
/// passes filter insertions closer than `0.25 · flow_width` to either
/// segment endpoint.
pub(super) fn annotate(
    points: &[(f64, f64)],
    width: f32,
    prev_tree: Option<&FloatLineDistanceTree<f32>>,
    annotated: &mut Vec<(f64, f64)>,
) -> Vec<(f64, f64)> {
    let min_spacing = f64::from(width) * 0.25;
    annotated.clear();
    if let Some(tree) = prev_tree {
        collect_crossings(points, tree, min_spacing, annotated);
    } else {
        annotated.extend_from_slice(points);
    }

    let mut segmented = Vec::with_capacity(annotated.len() + 8);
    for index in 0..annotated.len() - 1 {
        let (current, next) = (annotated[index], annotated[index + 1]);
        segmented.push(current);
        let (dx, dy) = (next.0 - current.0, next.1 - current.1);
        let length_squared = dx * dx + dy * dy;
        if length_squared > 255.0 {
            push_subdivisions(current, next, length_squared, min_spacing, &mut segmented);
        }
    }
    segmented.push(*annotated.last().unwrap());
    segmented
}

fn collect_crossings(
    points: &[(f64, f64)],
    tree: &FloatLineDistanceTree<f32>,
    min_spacing: f64,
    annotated: &mut Vec<(f64, f64)>,
) {
    let is_far = |point: (f64, f64)| -> bool {
        !tree.any_within_sqrt_le(
            [point.0 as f32, point.1 as f32],
            STRADDLE_SQUARED_LIMIT,
            EPSILON,
        )
    };
    annotated.reserve(points.len() * 2);
    let mut back_pos = points[0];
    let mut back_far = is_far(back_pos);
    annotated.push(back_pos);
    for &point in &points[1..] {
        let cur_far = is_far(point);
        if back_far != cur_far {
            push_segment_crossings(tree, back_pos, point, min_spacing, annotated);
        }
        annotated.push(point);
        back_pos = point;
        back_far = cur_far;
    }
}

fn push_segment_crossings(
    tree: &FloatLineDistanceTree<f32>,
    back_pos: (f64, f64),
    point: (f64, f64),
    min_spacing: f64,
    annotated: &mut Vec<(f64, f64)>,
) {
    let line = [
        [back_pos.0 as f32, back_pos.1 as f32],
        [point.0 as f32, point.1 as f32],
    ];
    for (position, _) in tree.intersections_sorted(line) {
        let pos = (f64::from(position[0]), f64::from(position[1]));
        if between(back_pos, pos, point, min_spacing) {
            annotated.push(pos);
        }
    }
}

fn push_subdivisions(
    current: (f64, f64),
    next: (f64, f64),
    length_squared: f64,
    min_spacing: f64,
    segmented: &mut Vec<(f64, f64)>,
) {
    let t = (MAX_LINE_LENGTH * MAX_LINE_LENGTH / length_squared).sqrt();
    let new_point_count = (1.0 / t) as usize;
    for j in 1..=new_point_count {
        let position = interpolate(current, next, f64::from(j as u32) * t);
        if between(current, position, next, min_spacing) {
            segmented.push(position);
        }
    }
}

/// `(a - b).norm() > min_spacing` — Eigen's `sqrt(squaredNorm)`, not `hypot`.
fn spaced(a: (f64, f64), b: (f64, f64), min_spacing: f64) -> bool {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    (dx * dx + dy * dy).sqrt() > min_spacing
}

/// Both flanking distances of the inserted `mid` point exceed the minimum
/// spacing (`hpp:118-120, 209-211`).
fn between(start: (f64, f64), mid: (f64, f64), end: (f64, f64), min_spacing: f64) -> bool {
    spaced(mid, start, min_spacing) && spaced(end, mid, min_spacing)
}

/// `curr · (1 − t) + next · t` at double precision (`hpp:198`).
fn interpolate(current: (f64, f64), next: (f64, f64), t: f64) -> (f64, f64) {
    (
        current.0 * (1.0 - t) + next.0 * t,
        current.1 * (1.0 - t) + next.1 * t,
    )
}
