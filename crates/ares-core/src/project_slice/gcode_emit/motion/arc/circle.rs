use super::{Point, distance};

#[derive(Clone, Copy)]
struct CircleEndpoints {
    scale: f64,
    parallel_area_threshold: f64,
    first: Point,
    last: Point,
    first_square: f64,
    last_square: f64,
    units_per_mm: f64,
}

impl CircleEndpoints {
    #[inline]
    fn new(first: Point, last: Point, units_per_mm: f64) -> Self {
        const PARALLEL_AREA_MM2: f64 = 1.0e-4;
        let scale = scaled_point(Point { x: 1.0, y: 0.0 }, units_per_mm).x;
        let parallel_area_threshold = PARALLEL_AREA_MM2 * scale * scale;
        let first = scaled_point(first, units_per_mm);
        let last = scaled_point(last, units_per_mm);
        Self {
            scale,
            parallel_area_threshold,
            first,
            last,
            first_square: first.x * first.x + first.y * first.y,
            last_square: last.x * last.x + last.y * last.y,
            units_per_mm,
        }
    }

    #[inline]
    fn circle_with_middle(self, middle: Point) -> Option<(Point, f64)> {
        let first = self.first;
        let middle = scaled_point(middle, self.units_per_mm);
        let last = self.last;
        let area =
            (first.y - middle.y) * (first.x - last.x) - (first.y - last.y) * (first.x - middle.x);
        if area.abs() <= self.parallel_area_threshold {
            return None;
        }
        let a = first.x * (middle.y - last.y) - first.y * (middle.x - last.x) + middle.x * last.y
            - last.x * middle.y;
        if a.abs() < 1.0 {
            return None;
        }
        let middle_square = middle.x * middle.x + middle.y * middle.y;
        let b = self.first_square * (last.y - middle.y)
            + middle_square * (first.y - last.y)
            + self.last_square * (middle.y - first.y);
        let c = self.first_square * (middle.x - last.x)
            + middle_square * (last.x - first.x)
            + self.last_square * (first.x - middle.x);
        let center_x = -b / (2.0 * a);
        let center_y = -c / (2.0 * a);
        let radius = (center_x - first.x).hypot(center_y - first.y) / self.scale;
        (radius <= 2_000.0).then_some((
            Point {
                x: center_x.round() * (1.0 / self.scale),
                y: center_y.round() * (1.0 / self.scale),
            },
            radius,
        ))
    }
}

pub(super) fn fit_circle(
    points: &[Point],
    tolerance: f64,
    units_per_mm: f64,
) -> Option<(Point, f64)> {
    let middle_index = points.len() / 2;
    let middle = if points.len() == 3 {
        points[middle_index]
    } else if points.len().is_multiple_of(2) {
        scaled_midpoint(points[middle_index], points[middle_index - 1], units_per_mm)
    } else {
        scaled_midpoint(
            points[middle_index - 1],
            points[middle_index + 1],
            units_per_mm,
        )
    };
    let endpoints = CircleEndpoints::new(points[0], points[points.len() - 1], units_per_mm);
    if let Some(circle) = endpoints.circle_with_middle(middle)
        && deviation_sum(points, circle, tolerance, units_per_mm, None).is_some()
    {
        return Some(circle);
    }
    let mut best = None::<((Point, f64), f64)>;
    for (index, &candidate) in points[1..points.len() - 1].iter().enumerate() {
        if index + 1 == middle_index {
            continue;
        }
        let Some(circle) = endpoints.circle_with_middle(candidate) else {
            continue;
        };
        let Some(deviation) = deviation_sum(
            points,
            circle,
            tolerance,
            units_per_mm,
            best.map(|(_, best_deviation)| best_deviation),
        ) else {
            continue;
        };
        if best.is_none_or(|(_, best_deviation)| deviation < best_deviation) {
            best = Some((circle, deviation));
        }
    }
    best.map(|(circle, _)| circle)
}

#[inline]
fn within_annulus_precheck(center: Point, point: Point, lower_sq: f64, upper_sq: f64) -> bool {
    let dx = center.x - point.x;
    let dy = center.y - point.y;
    let d2 = dx * dx + dy * dy;
    !(d2 > upper_sq || d2 < lower_sq)
}

fn deviation_sum(
    points: &[Point],
    circle: (Point, f64),
    tolerance: f64,
    units_per_mm: f64,
    best_deviation: Option<f64>,
) -> Option<f64> {
    if tolerance < 0.0 {
        return None;
    }
    let (center, radius) = circle;
    let margin = radius * 1.0e-12;
    let upper = radius + tolerance + margin;
    let upper_sq = upper * upper * 1.000_001;
    let lower = radius - tolerance - margin;
    let lower_sq = if lower > 0.0 {
        lower * lower * 0.999_999
    } else {
        0.0
    };
    let mut total = 0.0;
    for point in &points[1..points.len() - 1] {
        if !within_annulus_precheck(center, *point, lower_sq, upper_sq) {
            return None;
        }
        let deviation = (distance(center, *point) - radius).abs();
        if deviation > tolerance {
            return None;
        }
        total += deviation * deviation;
        if best_deviation.is_some_and(|best| total >= best) {
            return None;
        }
    }
    for pair in points.windows(2) {
        let dx = pair[1].x - pair[0].x;
        let dy = pair[1].y - pair[0].y;
        let denominator = dx * dx + dy * dy;
        let parameter = ((center.x - pair[0].x) * dx + (center.y - pair[0].y) * dy) / denominator;
        if !((5.0e-6)..(1.0 - 5.0e-6)).contains(&parameter) {
            continue;
        }
        let closest = Point {
            x: quantize(pair[0].x + parameter * dx, units_per_mm),
            y: quantize(pair[0].y + parameter * dy, units_per_mm),
        };
        if !within_annulus_precheck(center, closest, lower_sq, upper_sq) {
            return None;
        }
        let deviation = (distance(center, closest) - radius).abs();
        if deviation > tolerance {
            return None;
        }
        total += deviation * deviation;
        if best_deviation.is_some_and(|best| total >= best) {
            return None;
        }
    }
    Some(total)
}

#[inline]
fn scaled_point(point: Point, units_per_mm: f64) -> Point {
    Point {
        x: (point.x * units_per_mm).round(),
        y: (point.y * units_per_mm).round(),
    }
}

fn scaled_midpoint(left: Point, right: Point, units_per_mm: f64) -> Point {
    let left = scaled_point(left, units_per_mm);
    let right = scaled_point(right, units_per_mm);
    Point {
        x: ((left.x as i64 + right.x as i64) / 2) as f64 / units_per_mm,
        y: ((left.y as i64 + right.y as i64) / 2) as f64 / units_per_mm,
    }
}

#[inline]
fn quantize(value: f64, units_per_mm: f64) -> f64 {
    (value * units_per_mm).trunc() / units_per_mm
}
