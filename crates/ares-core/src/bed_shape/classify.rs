//! Shared `BuildVolume` bed classification (`BuildVolume.cpp:25-92`) and
//! geometry helpers used by both the print-volume gate and the bed shape
//! dialog (`BedShapeDialog.cpp:45-163`).

mod circle;
mod convex;

use crate::{Point2d, geometry::CoordinateScale};

pub(crate) use circle::fit_circle;
pub(crate) use convex::{convex_hull, is_convex_polygon, is_scaled_rectangle, point_in_convex};

/// `BuildVolume.hpp:106`: the plater-level epsilon.
pub(crate) const SCENE_EPSILON: f64 = 1e-4;

/// RANSAC-fitted circle in fixed coordinates (`BuildVolume.cpp:38-63`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Circle {
    pub(crate) center: [f64; 2],
    pub(crate) radius: f64,
}

/// `BuildVolume.cpp:15-21`: the bed's classified shape. `Rectangle` uses
/// `volume_state_bbox`; `Circle`, `Convex`, and `Custom` test per transformed
/// mesh vertex (`BuildVolume.cpp:384-422 object_state`); `Invalid` (fewer than
/// three points) keeps the bed extents for the bounding-box overlap precheck.
pub(crate) enum BedShape {
    Rectangle { min: [f64; 2], max: [f64; 2] },
    Circle(Circle),
    Convex { hull: Vec<[f64; 2]> },
    Custom { hull: Vec<[f64; 2]> },
    Invalid,
}

/// `BuildVolume::BuildVolume` (`BuildVolume.cpp:28-92`): classifies the
/// unscaled bed polygon. Rectangle requires at least 4 vertices whose scaled
/// signed area matches the bounding box; Circle fits a center/radius
/// (`:52-63`, vertex tolerance 0.005, midpoint undercut 3 mm); remaining
/// polygons with at least 3 vertices classify as `Convex` or `Custom` by
/// `m_convex_hull.area() - m_area < sqr(SCALED_EPSILON)`.
pub(crate) fn classify(area: &[Point2d]) -> BedShape {
    let (bed_min, bed_max) = extents(area);
    if is_scaled_rectangle(area) {
        BedShape::Rectangle {
            min: bed_min,
            max: bed_max,
        }
    } else if area.len() < 3 {
        BedShape::Invalid
    } else if let Some(circle) = fit_circle(area) {
        BedShape::Circle(circle)
    } else {
        let hull = convex_hull(area);
        if is_convex_polygon(area, &hull) {
            BedShape::Convex { hull }
        } else {
            BedShape::Custom { hull }
        }
    }
}

/// `BuildVolume.cpp:30-32`: printable-area xy extents.
pub(crate) fn extents(area: &[Point2d]) -> ([f64; 2], [f64; 2]) {
    let Some(first) = area.first() else {
        // `BoundingBoxBase()` defaults to a zero-origin point box.
        return ([0.0; 2], [0.0; 2]);
    };
    let mut min = [first.x, first.y];
    let mut max = [first.x, first.y];
    for point in &area[1..] {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
    }
    (min, max)
}

/// `BuildVolume::circle()` unscaled radius (`BuildVolume.cpp:38-63`).
pub(crate) fn circle_diameter(circle: &Circle) -> f64 {
    2.0 * circle.radius * CoordinateScale::Normal.factor()
}
