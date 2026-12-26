//! Scaled-integer circle fitting and deviation checks (`Circle.cpp:18-198`).

const PARALLEL_AREA_MM2: f64 = 1.0e-4;
const EPSILON_MM: f64 = 1.0e-4;
const MAX_RADIUS_MM: f64 = 2_000.0;
const ZERO_TOLERANCE: f64 = 5.0e-6;

#[derive(Clone, Copy)]
struct CircleEndpoints {
    parallel_area_threshold: f64,
    scaled_epsilon: f64,
    max_radius: f64,
    first: [f64; 2],
    last: [f64; 2],
    first_square: f64,
    last_square: f64,
}

impl CircleEndpoints {
    #[inline]
    fn new(first: [i64; 2], last: [i64; 2], units_per_mm: f64) -> Self {
        let first = [first[0] as f64, first[1] as f64];
        let last = [last[0] as f64, last[1] as f64];
        Self {
            parallel_area_threshold: PARALLEL_AREA_MM2 * units_per_mm * units_per_mm,
            scaled_epsilon: EPSILON_MM * units_per_mm,
            max_radius: MAX_RADIUS_MM * units_per_mm,
            first,
            last,
            first_square: first[0] * first[0] + first[1] * first[1],
            last_square: last[0] * last[0] + last[1] * last[1],
        }
    }

    #[inline]
    fn circle_with_middle(self, middle: [i64; 2]) -> Option<([i64; 2], f64)> {
        let [x1, y1] = self.first;
        let [x2, y2] = [middle[0] as f64, middle[1] as f64];
        let [x3, y3] = self.last;
        let area = (y1 - y2) * (x1 - x3) - (y1 - y3) * (x1 - x2);
        if area.abs() <= self.parallel_area_threshold {
            return None;
        }
        let a = x1 * (y2 - y3) - y1 * (x2 - x3) + x2 * y3 - x3 * y2;
        if a.abs() < self.scaled_epsilon {
            return None;
        }
        let middle_square = x2 * x2 + y2 * y2;
        let b = self.first_square * (y3 - y2)
            + middle_square * (y1 - y3)
            + self.last_square * (y2 - y1);
        let c = self.first_square * (x2 - x3)
            + middle_square * (x3 - x1)
            + self.last_square * (x1 - x2);
        let center_x = -b / (2.0 * a);
        let center_y = -c / (2.0 * a);
        let dx = center_x - x1;
        let dy = center_y - y1;
        let radius = (dx * dx + dy * dy).sqrt();
        (radius <= self.max_radius)
            .then_some(([center_x.round() as i64, center_y.round() as i64], radius))
    }
}

pub(super) fn fit_circle(
    points: &[[i64; 2]],
    scaled_tolerance: f64,
    units_per_mm: f64,
) -> Option<([i64; 2], f64)> {
    let count = points.len();
    let middle_index = count / 2;
    let endpoints = CircleEndpoints::new(points[0], points[count - 1], units_per_mm);
    if count == 3 {
        return endpoints
            .circle_with_middle(points[middle_index])
            .filter(|&circle| !is_over_deviation(points, circle, scaled_tolerance));
    }
    let middle = if count.is_multiple_of(2) {
        midpoint(points[middle_index], points[middle_index - 1])
    } else {
        midpoint(points[middle_index - 1], points[middle_index + 1])
    };
    if let Some(circle) = endpoints.circle_with_middle(middle)
        && !is_over_deviation(points, circle, scaled_tolerance)
    {
        return Some(circle);
    }
    let mut best = None::<(([i64; 2], f64), f64)>;
    for (offset, &candidate) in points[1..count - 1].iter().enumerate() {
        if offset + 1 == middle_index {
            continue;
        }
        let Some(circle) = endpoints.circle_with_middle(candidate) else {
            continue;
        };
        let Some(deviation) = deviation_sum_squared(points, circle, scaled_tolerance) else {
            continue;
        };
        if best.is_none_or(|(_, best_deviation)| deviation < best_deviation) {
            best = Some((circle, deviation));
        }
    }
    best.map(|(circle, _)| circle)
}

fn is_over_deviation(
    points: &[[i64; 2]],
    (center, radius): ([i64; 2], f64),
    tolerance: f64,
) -> bool {
    for index in 0..points.len() - 1 {
        if index != 0 && (scaled_distance(points[index], center) - radius).abs() > tolerance {
            return true;
        }
        if let Some(closest) = closest_perpendicular_point(points[index], points[index + 1], center)
            && (scaled_distance(closest, center) - radius).abs() > tolerance
        {
            return true;
        }
    }
    false
}

fn deviation_sum_squared(
    points: &[[i64; 2]],
    (center, radius): ([i64; 2], f64),
    tolerance: f64,
) -> Option<f64> {
    let mut total = 0.0;
    for &point in &points[1..points.len() - 1] {
        let deviation = (scaled_distance(point, center) - radius).abs();
        total += deviation * deviation;
        if deviation > tolerance {
            return None;
        }
    }
    for pair in points.windows(2) {
        if let Some(closest) = closest_perpendicular_point(pair[0], pair[1], center) {
            let deviation = (scaled_distance(closest, center) - radius).abs();
            total += deviation * deviation;
            if deviation > tolerance {
                return None;
            }
        }
    }
    Some(total)
}

#[inline]
fn closest_perpendicular_point(p1: [i64; 2], p2: [i64; 2], center: [i64; 2]) -> Option<[i64; 2]> {
    let x1 = p1[0] as f64;
    let y1 = p1[1] as f64;
    let x2 = p2[0] as f64;
    let y2 = p2[1] as f64;
    let x_dif = x2 - x1;
    let y_dif = y2 - y1;
    let num = (center[0] as f64 - x1) * x_dif + (center[1] as f64 - y1) * y_dif;
    let denom = x_dif * x_dif + y_dif * y_dif;
    let t = num / denom;
    if !(ZERO_TOLERANCE..=1.0 - ZERO_TOLERANCE).contains(&t) {
        return None;
    }
    Some([(x1 + t * (x2 - x1)) as i64, (y1 + t * (y2 - y1)) as i64])
}

#[inline]
pub(super) fn scaled_distance(left: [i64; 2], right: [i64; 2]) -> f64 {
    let dx = (left[0] - right[0]) as f64;
    let dy = (left[1] - right[1]) as f64;
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn midpoint(left: [i64; 2], right: [i64; 2]) -> [i64; 2] {
    [(left[0] + right[0]) / 2, (left[1] + right[1]) / 2]
}
