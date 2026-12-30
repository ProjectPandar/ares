use super::{Line, Point, Polygon};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExPolygon {
    contour: Polygon,
    holes: Vec<Polygon>,
}

impl ExPolygon {
    pub fn new(contour: Polygon, holes: Vec<Polygon>) -> Self {
        Self { contour, holes }
    }

    pub fn contour(&self) -> &Polygon {
        &self.contour
    }

    pub fn holes(&self) -> &[Polygon] {
        &self.holes
    }

    /// `ExPolygon::contains` (`ExPolygon.cpp:115-125`) with
    /// `border_result = true`: on the outline is inside, on a hole edge is
    /// inside; only a point strictly inside a hole is outside.
    pub fn contains(&self, point: &Point) -> bool {
        self.contour.contains(point)
            && !self
                .holes
                .iter()
                .any(|hole| super::clipper::point_in_polygon(*point, hole.points()) == 1)
    }

    pub(crate) fn holes_mut(&mut self) -> &mut Vec<Polygon> {
        &mut self.holes
    }

    pub(crate) fn into_parts(self) -> (Polygon, Vec<Polygon>) {
        (self.contour, self.holes)
    }

    pub(crate) fn douglas_peucker(&mut self, tolerance: f64) {
        self.contour.douglas_peucker(tolerance);
        for hole in &mut self.holes {
            hole.douglas_peucker(tolerance);
        }
    }

    /// `ExPolygon::symmetric_y` (`ExPolygon.cpp:149`): mirror contour + holes X.
    pub(crate) fn symmetric_y(&mut self, x_axis: super::Coord) {
        self.contour.symmetric_y(x_axis);
        for hole in &mut self.holes {
            hole.symmetric_y(x_axis);
        }
    }

    /// `ExPolygon::point_projection` (`ExPolygon.cpp:138-155`): nearest
    /// outline point over the contour and all holes.
    pub(crate) fn point_projection(&self, point: Point) -> Point {
        if self.holes.is_empty() {
            return self.contour.point_projection(point);
        }
        let mut closest = Point::new(0, 0);
        let mut minimum = f64::MAX;
        for polygon in std::iter::once(&self.contour).chain(&self.holes) {
            let candidate = polygon.point_projection(point);
            let dx = (candidate.x() - point.x()) as f64;
            let dy = (candidate.y() - point.y()) as f64;
            let distance = dx * dx + dy * dy;
            if distance < minimum {
                minimum = distance;
                closest = candidate;
            }
        }
        closest
    }

    pub(crate) fn lines(&self) -> Vec<Line> {
        let mut lines = self.contour.lines();
        for hole in &self.holes {
            lines.extend(hole.lines());
        }
        lines
    }

    pub(crate) fn on_boundary(&self, point: Point, epsilon: f64) -> bool {
        self.contour.on_boundary(point, epsilon)
            || self
                .holes
                .iter()
                .any(|hole| hole.on_boundary(point, epsilon))
    }

    pub(crate) fn area(&self) -> f64 {
        self.holes
            .iter()
            .fold(self.contour.area(), |area, hole| area + hole.area())
    }
}

pub(crate) fn keep_largest_contour_only(expolygons: &mut Vec<ExPolygon>) {
    if expolygons.len() <= 1 {
        return;
    }

    let mut largest_area = 0.0;
    let mut largest_index = None;
    for (index, expolygon) in expolygons.iter().enumerate() {
        let area = expolygon.contour.area();
        if area > largest_area {
            largest_area = area;
            largest_index = Some(index);
        }
    }

    let largest = expolygons.swap_remove(
        largest_index.expect("multiple ExPolygons must include a positive signed contour"),
    );
    expolygons.clear();
    expolygons.push(largest);
}
