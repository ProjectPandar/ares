//! Printable-area bound with the `scale_(2.0)` tolerance.

use super::{BoundingBox, Group, Point, Polygon, scale};
use crate::project_slice::bed_open_edge::{BedOpenEdge, open_edge};

pub(super) fn plate_bbox(
    plate: &Polygon,
    offset: Point,
    edge: Option<BedOpenEdge>,
) -> Option<BoundingBox> {
    if plate.points().len() < 3 {
        return None;
    }
    let translated: Vec<Point> = plate
        .points()
        .iter()
        .map(|p| Point::new(p.x() + offset.x(), p.y() + offset.y()))
        .collect();
    let first = *translated.first()?;
    let mut group = Group::new(first);
    for &point in &translated[1..] {
        group.merge_buggy(point);
    }
    if !(group.min.x() < group.max.x() && group.min.y() < group.max.y()) {
        return None;
    }
    let tolerance = scale(2.0);
    let mut min = [
        (group.min.x() - tolerance) as f64,
        (group.min.y() - tolerance) as f64,
    ];
    let mut max = [
        (group.max.x() + tolerance) as f64,
        (group.max.y() + tolerance) as f64,
    ];
    open_edge(&mut min, &mut max, edge);
    Some(BoundingBox::new(
        Point::new(min[0] as i64, min[1] as i64),
        Point::new(max[0] as i64, max[1] as i64),
    ))
}
