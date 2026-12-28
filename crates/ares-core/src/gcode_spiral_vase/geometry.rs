//! Spiral-vase geometry helpers — polyline length, point projection.

pub(super) fn distance_f32(start: [f32; 2], end: [f32; 2]) -> f32 {
    // `SpiralVase.cpp:19`: `pow(a.x - b.x, 2)` promotes the `float` delta to `double`
    // before squaring, summing, and taking `sqrt`, then narrows back to `float`.
    let dx = f64::from(start[0] - end[0]);
    let dy = f64::from(start[1] - end[1]);
    (dx * dx + dy * dy).sqrt() as f32
}

pub(super) fn nearest_point_on_polyline(points: &[[f32; 2]], point: [f32; 2]) -> Option<[f32; 2]> {
    points
        .windows(2)
        .map(|segment| project_point_to_segment(segment[0], segment[1], point))
        .min_by(|left, right| distance_f32(*left, point).total_cmp(&distance_f32(*right, point)))
}

pub(super) fn project_point_to_segment(
    start: [f32; 2],
    end: [f32; 2],
    point: [f32; 2],
) -> [f32; 2] {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f32::EPSILON {
        return start;
    }
    let t = (((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / length_squared)
        .clamp(0.0, 1.0);
    [start[0] + dx * t, start[1] + dy * t]
}
