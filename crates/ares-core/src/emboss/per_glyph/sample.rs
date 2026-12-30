use crate::arrangement::SCALING_FACTOR;
use crate::emboss::EmbossError;
use crate::geometry::{BoundingBox, ExPolygon, FloatLineDistanceTree, Point, Polygon};

#[derive(Clone)]
pub(super) struct PolygonPoint {
    pub(super) index: usize,
    pub(super) point: Point,
}

#[derive(Clone)]
pub(super) struct TextLine {
    pub(super) polygon: Polygon,
    pub(super) start: PolygonPoint,
    pub(super) y: f32,
}

impl TextLine {
    fn empty() -> Self {
        Self {
            polygon: Polygon::new(Vec::new()),
            start: PolygonPoint {
                index: 0,
                point: Point::new(0, 0),
            },
            y: 0.0,
        }
    }
}

struct PointWalk<'a> {
    polygon: &'a Polygon,
    distance_sq: f64,
}

impl PointWalk<'_> {
    fn step(
        &self,
        polygon_point: &mut PolygonPoint,
        index: usize,
        is_first: bool,
        is_reverse: bool,
    ) -> bool {
        let size = self.polygon.points().len();
        if size == 0 {
            return false;
        }
        let ii = (index + polygon_point.index) % size;
        let point = self.polygon.points()[ii];
        let delta_x = (point.x() - polygon_point.point.x()) as f64;
        let delta_y = (point.y() - polygon_point.point.y()) as f64;
        let distance = delta_x * delta_x + delta_y * delta_y;
        if distance < self.distance_sq {
            return false;
        }
        if is_first {
            let factor = (self.distance_sq / distance).sqrt();
            polygon_point.point = Point::new(
                polygon_point.point.x() + (delta_x * factor).round() as i64,
                polygon_point.point.y() + (delta_y * factor).round() as i64,
            );
            return true;
        }
        let ii2 = if is_reverse {
            (ii + 1) % size
        } else {
            (ii + size - 1) % size
        };
        polygon_point.index = if is_reverse { ii } else { ii2 };
        let point2 = self.polygon.points()[ii2];
        let line_x = (point2.x() - point.x()) as f64;
        let line_y = (point2.y() - point.y()) as f64;
        let a = line_x * line_x + line_y * line_y;
        let b = 2.0 * (delta_x * line_x + delta_y * line_y);
        let c = delta_x * delta_x + delta_y * delta_y - self.distance_sq;
        let discriminant = b * b - 4.0 * a * c;
        if discriminant < 0.0 {
            polygon_point.point = point;
            return true;
        }
        let discriminant = discriminant.sqrt();
        let t1 = (-b - discriminant) / (2.0 * a);
        let t2 = (-b + discriminant) / (2.0 * a);
        let t = t1.min(t2);
        if !(0.0..=1.0).contains(&t) {
            polygon_point.point = point;
            return true;
        }
        polygon_point.point = Point::new(
            point.x() + (t * line_x) as i64,
            point.y() + (t * line_y) as i64,
        );
        true
    }
}

fn point_in_forward_distance(distance: i64, point: &mut PolygonPoint, polygon: &Polygon) {
    let walk = PointWalk {
        polygon,
        distance_sq: distance as f64 * distance as f64,
    };
    let mut is_first = true;
    for i in 1..polygon.points().len() {
        if walk.step(point, i, is_first, false) {
            return;
        }
        is_first = false;
    }
}

fn point_in_reverse_distance(distance: i64, point: &mut PolygonPoint, polygon: &Polygon) {
    let walk = PointWalk {
        polygon,
        distance_sq: distance as f64 * distance as f64,
    };
    let mut is_first = true;
    for i in (1..=polygon.points().len()).rev() {
        if walk.step(point, i, is_first, true) {
            return;
        }
        is_first = false;
    }
}

pub(super) fn calculate_angle(
    distance: i64,
    polygon_point: &PolygonPoint,
    polygon: &Polygon,
) -> f64 {
    let mut first = polygon_point.clone();
    let mut second = polygon_point.clone();
    point_in_forward_distance(distance, &mut first, polygon);
    point_in_reverse_distance(distance, &mut second, polygon);
    let surface_x = second.point.x() - first.point.x();
    let surface_y = second.point.y() - first.point.y();
    let normal_x = -surface_y;
    let normal_y = surface_x;
    (normal_y as f64).atan2(normal_x as f64)
}

pub(super) fn sample_slice(
    line: &TextLine,
    bounds: &[Option<BoundingBox>],
    scale: f64,
) -> Vec<PolygonPoint> {
    let mut first_right_index = 0usize;
    for bb in bounds {
        let Some(bb) = bb else {
            continue;
        };
        if bb.min().x() < 0 {
            first_right_index += 1;
        } else {
            break;
        }
    }
    let mut samples = vec![
        PolygonPoint {
            index: 0,
            point: Point::new(0, 0),
        };
        bounds.len()
    ];
    let mut shapes_x_cursor: i64 = 0;
    let mut cursor = line.start.clone();
    let create_sample = |bb: &Option<BoundingBox>,
                         is_reverse: bool,
                         shapes_x_cursor: &mut i64,
                         cursor: &mut PolygonPoint|
     -> PolygonPoint {
        let Some(bb) = bb else {
            return cursor.clone();
        };
        let center = bb.center();
        let shape_distance = *shapes_x_cursor - center.x();
        *shapes_x_cursor = center.x();
        let distance_mm = shape_distance as f64 * scale;
        let distance_polygon = (distance_mm / SCALING_FACTOR).round() as i64;
        if is_reverse {
            point_in_forward_distance(distance_polygon, cursor, &line.polygon);
        } else {
            point_in_reverse_distance(distance_polygon, cursor, &line.polygon);
        }
        cursor.clone()
    };
    for index in first_right_index..bounds.len() {
        samples[index] = create_sample(&bounds[index], true, &mut shapes_x_cursor, &mut cursor);
    }
    if first_right_index < bounds.len() {
        shapes_x_cursor = bounds[first_right_index]
            .as_ref()
            .map_or(0, |bb| bb.center().x());
        cursor = samples[first_right_index].clone();
    } else {
        shapes_x_cursor = 0;
        cursor = line.start.clone();
    }
    for index_plus_one in (1..=first_right_index).rev() {
        let index = index_plus_one - 1;
        samples[index] = create_sample(&bounds[index], false, &mut shapes_x_cursor, &mut cursor);
    }
    samples
}

fn push_polygon_lines<'a>(
    polygon: &'a Polygon,
    lines: &mut Vec<[[f64; 2]; 2]>,
    owners: &mut Vec<(&'a Polygon, usize)>,
) {
    let points = polygon.points();
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        lines.push([[a.x() as f64, a.y() as f64], [b.x() as f64, b.y() as f64]]);
        owners.push((polygon, index));
    }
}

pub(super) fn select_closest_contour(
    line_contours: &[Vec<ExPolygon>],
) -> Result<Vec<TextLine>, EmbossError> {
    let mut result = Vec::with_capacity(line_contours.len());
    for expolygons in line_contours {
        if expolygons.is_empty() {
            result.push(TextLine::empty());
            continue;
        }
        let mut lines: Vec<[[f64; 2]; 2]> = Vec::new();
        let mut owners: Vec<(&Polygon, usize)> = Vec::new();
        for expolygon in expolygons {
            for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
                push_polygon_lines(polygon, &mut lines, &mut owners);
            }
        }
        let tree = FloatLineDistanceTree::<f64>::new(lines);
        let Some(hit) = tree.nearest_within([0.0, 0.0], f64::INFINITY) else {
            result.push(TextLine::empty());
            continue;
        };
        let Some(&(polygon, point_index)) = owners.get(hit.index) else {
            result.push(TextLine::empty());
            continue;
        };
        result.push(TextLine {
            polygon: polygon.clone(),
            start: PolygonPoint {
                index: point_index,
                point: Point::new(hit.point[0] as i64, hit.point[1] as i64),
            },
            y: 0.0,
        });
    }
    Ok(result)
}
