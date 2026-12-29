//! `IslandLocator` (`ConnectedBodies.cpp:122-160`, `ConnectedBodies.hpp:25-47`).

use crate::geometry::{BoundingBox, ExPolygon, Point};

pub(super) struct IslandLocator<'a> {
    islands: &'a [ExPolygon],
    boxes: Vec<BoundingBox>,
    alone: Vec<bool>,
}

pub(super) fn extents(island: &ExPolygon) -> BoundingBox {
    BoundingBox::from_expolygon(island)
        .unwrap_or_else(|| BoundingBox::new(Point::new(0, 0), Point::new(0, 0)))
}

fn mark_touching(boxes: &[BoundingBox], alone: &mut [bool]) {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by_key(|&index| boxes[index].min().x());
    for (position, &left) in order.iter().enumerate() {
        let left_box = boxes[left];
        for &right in &order[position + 1..] {
            if boxes[right].min().x() > left_box.max().x() {
                break;
            }
            if left_box.overlap(boxes[right]) {
                alone[left] = false;
                alone[right] = false;
            }
        }
    }
}

impl<'a> IslandLocator<'a> {
    pub(super) fn new(islands: &'a [ExPolygon], margin: i64, tell_apart: bool) -> Self {
        let boxes: Vec<BoundingBox> = islands
            .iter()
            .map(|island| extents(island).inflated(margin))
            .collect();
        let mut alone = vec![true; islands.len()];
        if tell_apart {
            mark_touching(&boxes, &mut alone);
        }
        Self {
            islands,
            boxes,
            alone,
        }
    }

    pub(super) fn boxes(&self) -> &[BoundingBox] {
        &self.boxes
    }

    pub(super) fn holds(&self, island: usize, point: Point, strict: bool) -> bool {
        self.boxes[island].contains(point)
            && ((self.alone[island] && !strict) || self.islands[island].contains(&point))
    }

    pub(super) fn find(&self, point: Point, strict: bool) -> (i32, f64) {
        let mut nearest = -1;
        let mut distance = f64::MAX;
        for index in 0..self.boxes.len() {
            if !self.boxes[index].contains(point) {
                continue;
            }
            if (self.alone[index] && !strict) || self.islands[index].contains(&point) {
                return (index as i32, 0.0);
            }
            let projection = self.islands[index].point_projection(point);
            let dx = (projection.x() - point.x()) as f64;
            let dy = (projection.y() - point.y()) as f64;
            let candidate = dx * dx + dy * dy;
            if candidate < distance {
                distance = candidate;
                nearest = index as i32;
            }
        }
        (nearest, distance)
    }
}
