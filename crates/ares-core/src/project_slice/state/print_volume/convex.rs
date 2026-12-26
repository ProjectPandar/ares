//! Convex and scaled-area helpers of the print-volume bed shape classification.

use super::SCENE_EPSILON;
use crate::geometry::CoordinateScale;

/// `BuildVolume.cpp:30-41`: scaled `printable_area` matches its bounding-box area within
/// `sqr(SCALED_EPSILON)` and has at least 4 vertices.
pub(super) fn is_scaled_rectangle(area: &[crate::Point2d]) -> bool {
    if area.len() < 4 {
        return false;
    }
    let scaled: Vec<[f64; 2]> = area.iter().map(|p| scale_point([p.x, p.y])).collect();
    let min = scaled.iter().fold([f64::INFINITY; 2], |acc, p| {
        [acc[0].min(p[0]), acc[1].min(p[1])]
    });
    let max = scaled.iter().fold([f64::NEG_INFINITY; 2], |acc, p| {
        [acc[0].max(p[0]), acc[1].max(p[1])]
    });
    let bbox_area = (max[0] - min[0]) * (max[1] - min[1]);
    (signed_area(&scaled) - bbox_area).abs() < scaled_epsilon_sq()
}

/// `BuildVolume.cpp:79`: `m_convex_hull.area() - m_area < sqr(SCALED_EPSILON)`.
pub(super) fn is_convex_polygon(area: &[crate::Point2d], hull: &[[f64; 2]]) -> bool {
    let scaled_area: Vec<[f64; 2]> = area.iter().map(|p| scale_point([p.x, p.y])).collect();
    let scaled_hull: Vec<[f64; 2]> = hull.iter().map(|&p| scale_point(p)).collect();
    (signed_area(&scaled_hull) - signed_area(&scaled_area)) < scaled_epsilon_sq()
}

fn scale_point(point: [f64; 2]) -> [f64; 2] {
    let scale = CoordinateScale::Normal;
    point.map(|v| {
        scale
            .checked_scale(v)
            .map_or_else(|| scale.scaled_delta(v), |coord| coord as f64)
    })
}

fn scaled_epsilon_sq() -> f64 {
    let eps = CoordinateScale::Normal.scaled_delta(SCENE_EPSILON);
    eps * eps
}

/// `Polygon::area` (`Polygon.cpp:65-77`): signed shoelace area.
fn signed_area(points: &[[f64; 2]]) -> f64 {
    let Some(&(mut prev)) = points.last() else {
        return 0.0;
    };
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for &curr in points {
        sum += prev[0] * curr[1] - prev[1] * curr[0];
        prev = curr;
    }
    0.5 * sum
}

/// Andrew's monotone chain convex hull.
pub(super) fn convex_hull(points: &[crate::Point2d]) -> Vec<[f64; 2]> {
    let mut pts: Vec<[f64; 2]> = points.iter().map(|p| [p.x, p.y]).collect();
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Point-in-convex-polygon (CCW hull).
pub(super) fn point_in_convex(hull: &[[f64; 2]], p: [f64; 2]) -> bool {
    (0..hull.len()).all(|i| {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        cross >= 0.0
    })
}
