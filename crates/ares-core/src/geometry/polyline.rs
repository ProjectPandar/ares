use super::{Point, ThickLine};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Polyline {
    points: Vec<Point>,
}

impl Polyline {
    pub(crate) fn new(points: Vec<Point>) -> Self {
        Self { points }
    }

    pub(crate) fn points(&self) -> &[Point] {
        &self.points
    }

    pub(crate) fn points_mut(&mut self) -> &mut Vec<Point> {
        &mut self.points
    }

    pub(crate) fn into_points(self) -> Vec<Point> {
        self.points
    }

    pub(crate) fn front(&self) -> Option<Point> {
        self.points.first().copied()
    }

    pub(crate) fn back(&self) -> Option<Point> {
        self.points.last().copied()
    }

    pub(crate) fn reverse(&mut self) {
        self.points.reverse();
    }

    pub(crate) fn append_points(&mut self, points: impl IntoIterator<Item = Point>) {
        self.points.extend(points);
    }
    pub(crate) fn is_valid(&self) -> bool {
        self.points.len() >= 2
    }

    pub(crate) fn length(&self) -> f64 {
        points_length(&self.points)
    }

    /// `Polyline::clip_end` (`Polyline.cpp:61-81`) — removes `distance` from the
    /// polyline tail, walking back whole segments and interpolating the final
    /// partial segment with `.cast<coord_t>()` (truncation). Plain `Polyline`
    /// carries no `fitting_result`, so the arc-clip bookkeeping is omitted.
    pub(crate) fn clip_end(&mut self, distance: f64) {
        clip_points_end(&mut self.points, distance);
    }
}

fn clip_points_end(points: &mut Vec<Point>, mut distance: f64) {
    while distance > 0.0 {
        let Some(last_point) = points.last().copied() else {
            return;
        };
        points.pop();
        let Some(new_last) = points.last().copied() else {
            return;
        };
        let vx = (new_last.x() - last_point.x()) as f64;
        let vy = (new_last.y() - last_point.y()) as f64;
        let lsqr = vx * vx + vy * vy;
        if lsqr > distance * distance {
            let t = distance / lsqr.sqrt();
            points.push(Point::new(
                (last_point.x() as f64 + vx * t) as i64,
                (last_point.y() as f64 + vy * t) as i64,
            ));
            break;
        }
        distance -= lsqr.sqrt();
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ThickPolyline {
    pub(crate) points: Vec<Point>,
    pub(crate) width: Vec<f64>,
    pub(crate) endpoints: (bool, bool),
}

pub(crate) fn points_length(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|points| super::Line::new(points[0], points[1]).length())
        .sum()
}

impl ThickPolyline {
    pub(crate) fn length(&self) -> f64 {
        points_length(&self.points)
    }

    pub(crate) fn reverse(&mut self) {
        self.points.reverse();
        self.width.reverse();
        self.endpoints = (self.endpoints.1, self.endpoints.0);
    }

    pub(crate) fn clear(&mut self) {
        self.points.clear();
        self.width.clear();
    }

    pub(crate) fn thicklines(&self) -> Vec<ThickLine> {
        self.points
            .windows(2)
            .enumerate()
            .map(|(index, points)| {
                ThickLine::with_widths(
                    points[0],
                    points[1],
                    self.width[2 * index],
                    self.width[2 * index + 1],
                )
            })
            .collect()
    }

    pub(crate) fn start_at_index(&mut self, index: usize) {
        if index != 0
            && index + 1 != self.points.len()
            && self.points.first() == self.points.last()
            && self.width.first() == self.width.last()
        {
            self.points.pop();
            self.points.rotate_left(index);
            self.width.rotate_left(2 * index);
            self.points.push(self.points[0]);
        }
    }

    /// `ThickPolyline` inherits `Polyline::clip_end` (`Polyline.hpp:262`, `Polyline.cpp:61-81`).
    pub(crate) fn clip_end(&mut self, distance: f64) {
        clip_points_end(&mut self.points, distance);
    }
}

pub(crate) fn to_thick_polylines(polylines: Vec<Polyline>, width: f64) -> Vec<ThickPolyline> {
    polylines
        .into_iter()
        .map(|polyline| {
            let points = polyline.into_points();
            ThickPolyline {
                width: vec![width; (points.len() - 1) * 2],
                points,
                endpoints: (false, false),
            }
        })
        .collect()
}
