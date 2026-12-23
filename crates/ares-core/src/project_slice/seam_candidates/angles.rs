use crate::geometry::{CoordinateScale, Point};

pub(super) fn edge_lengths(points: &[Point], scale: CoordinateScale) -> Vec<f32> {
    let mut lengths = points
        .windows(2)
        .map(|edge| point_distance_mm(edge[0], edge[1], scale) as f32)
        .collect::<Vec<_>>();
    lengths.push(point_distance_mm(points[0], points[points.len() - 1], scale).max(0.1) as f32);
    lengths
}

pub(super) fn vertex_angles(points: &[Point], lengths: &[f32], min_arm_length: f32) -> Vec<f32> {
    let mut result = vec![0.0; points.len()];
    let mut previous = 0_usize;
    let mut current = 0;
    let mut next = 0;
    let mut distance_to_previous = 0.0;
    let mut distance_to_next = 0.0;

    while distance_to_previous < min_arm_length {
        previous = previous.checked_sub(1).unwrap_or(points.len() - 1);
        distance_to_previous += lengths[previous];
    }
    while current < points.len() {
        while distance_to_previous - lengths[previous] > min_arm_length {
            distance_to_previous -= lengths[previous];
            previous = (previous + 1) % points.len();
        }
        while distance_to_next < min_arm_length {
            distance_to_next += lengths[next];
            next = (next + 1) % points.len();
        }
        result[current] = signed_angle(
            vector(points[previous], points[current]),
            vector(points[current], points[next]),
        );
        let current_distance = lengths[current];
        current += 1;
        distance_to_previous += current_distance;
        distance_to_next -= current_distance;
    }
    result
}

pub(super) fn signed_area(points: &[Point]) -> f64 {
    let mut previous = points[points.len() - 1];
    let mut doubled_negative_area = 0.0;
    for &current in points {
        doubled_negative_area +=
            (previous.x() as f64 + current.x() as f64) * (previous.y() as f64 - current.y() as f64);
        previous = current;
    }
    -doubled_negative_area * 0.5
}

fn point_distance_mm(left: Point, right: Point, scale: CoordinateScale) -> f64 {
    let left_x = scale.unscale(left.x());
    let left_y = scale.unscale(left.y());
    let right_x = scale.unscale(right.x());
    let right_y = scale.unscale(right.y());
    let dx = left_x - right_x;
    let dy = left_y - right_y;
    (dx * dx + dy * dy).sqrt()
}

fn vector(from: Point, to: Point) -> [f64; 2] {
    [(to.x() - from.x()) as f64, (to.y() - from.y()) as f64]
}

fn signed_angle(first: [f64; 2], second: [f64; 2]) -> f32 {
    let cross = first[0] * second[1] - first[1] * second[0];
    let dot = first[0] * second[0] + first[1] * second[1];
    cross.atan2(dot) as f32
}
