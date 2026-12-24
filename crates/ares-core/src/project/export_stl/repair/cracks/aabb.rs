//! CGAL AABB tree over border segments, in the upstream build and traversal
//! order (`AABB_tree.h`, `AABB_node.h`, `AABB_traits_3.h`).

use super::super::aabb_tree::{AabbTree, Point, Visitor, segment_bounds};

pub(super) struct SegmentTree {
    segments: Vec<(usize, Point, Point)>,
    tree: AabbTree,
}

impl SegmentTree {
    pub(super) fn new(mut segments: Vec<(usize, Point, Point)>) -> Self {
        segments.sort_by_key(|segment| segment.0);
        let boxes = segments
            .iter()
            .map(|&(_, a, b)| segment_bounds(a, b))
            .collect();
        let tree = AabbTree::new(boxes, |index, axis| segments[index].1[axis]);
        Self { segments, tree }
    }

    pub(super) fn closest(
        &self,
        query: Point,
        squared_tolerance: f64,
        mut consider: impl FnMut(usize, Point),
    ) {
        let mut visitor = Closest {
            segments: &self.segments,
            query,
            squared_tolerance,
            consider: &mut consider,
        };
        self.tree.traverse(query, &mut visitor);
    }
}

struct Closest<'a, F: FnMut(usize, Point)> {
    segments: &'a [(usize, Point, Point)],
    query: Point,
    squared_tolerance: f64,
    consider: &'a mut F,
}

impl<F: FnMut(usize, Point)> Visitor for Closest<'_, F> {
    fn leaf(&mut self, index: usize) {
        let (_, a, b) = self.segments[index];
        (self.consider)(index, super::project(self.query, a, b));
    }

    fn enter(&mut self, distance: f64, farthest: f64) -> bool {
        distance <= self.squared_tolerance && farthest >= self.squared_tolerance
    }

    fn after_left(&mut self, _distance: f64) -> bool {
        true
    }

    fn child_checks(&self, range: usize) -> (bool, bool) {
        match range {
            2 => (false, false),
            3 => (false, true),
            _ => (true, true),
        }
    }
}
