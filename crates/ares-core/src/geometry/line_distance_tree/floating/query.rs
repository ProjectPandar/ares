//! Containing-box order and strict hits: `AABBTreeIndirect.hpp:552-632`.

use super::super::segment::distance_squared;
use super::{Bounds, FloatLineDistanceTree, FloatLineHit, NativeFloat, NodeKind};

pub(super) fn nearest<F: NativeFloat>(
    tree: &FloatLineDistanceTree<F>,
    origin: [F; 2],
    limit: F,
) -> Option<FloatLineHit<F>> {
    if tree.nodes.is_empty() {
        return None;
    }
    let mut query = Query {
        tree,
        origin,
        limit,
        hit: None,
    };
    query.visit(0);
    query.hit
}

/// AABBTreeIndirect.hpp:639–667 visits left then right with strict limits.
pub(super) fn radius<F: NativeFloat>(
    tree: &FloatLineDistanceTree<F>,
    origin: [F; 2],
    limit: F,
) -> Vec<usize> {
    let mut found = Vec::new();
    if !tree.nodes.is_empty() {
        radius_visit(tree, origin, limit, 0, &mut found);
    }
    found
}
fn radius_visit<F: NativeFloat>(
    tree: &FloatLineDistanceTree<F>,
    origin: [F; 2],
    limit: F,
    index: usize,
    found: &mut Vec<usize>,
) {
    match tree.nodes[index].kind {
        NodeKind::Leaf(line) => {
            let line = line as usize;
            let [a, b] = tree.lines[line];
            if distance_squared(a, b, origin).0 < limit {
                found.push(line);
            }
        }
        NodeKind::Inner(right_child) => {
            for child in [index + 1, right_child as usize] {
                if exterior(tree.nodes[child].bounds, origin) < limit {
                    radius_visit(tree, origin, limit, child, found);
                }
            }
        }
    }
}

struct Query<'a, F> {
    tree: &'a FloatLineDistanceTree<F>,
    origin: [F; 2],
    limit: F,
    hit: Option<FloatLineHit<F>>,
}

impl<F: NativeFloat> Query<'_, F> {
    fn visit(&mut self, index: usize) {
        let node = self.tree.nodes[index];
        match node.kind {
            NodeKind::Leaf(line) => {
                let line = line as usize;
                let [a, b] = self.tree.lines[line];
                let (distance, point) = distance_squared(a, b, self.origin);
                if distance < self.limit {
                    self.limit = distance;
                    self.hit = Some(FloatLineHit {
                        index: line,
                        squared_distance: distance,
                        point,
                    });
                }
            }
            NodeKind::Inner(right_child) => self.visit_children(index, right_child as usize),
        }
    }

    fn visit_children(&mut self, index: usize, right: usize) {
        let left = index + 1;
        let left_bounds = self.tree.nodes[left].bounds;
        let right_bounds = self.tree.nodes[right].bounds;
        let looked_left = contains(left_bounds, self.origin);
        let looked_right = contains(right_bounds, self.origin);
        if looked_left {
            self.visit(left);
            if self.limit <= F::ZERO {
                return;
            }
        }
        if looked_right {
            self.visit(right);
            if self.limit <= F::ZERO {
                return;
            }
        }
        let left_distance = exterior(left_bounds, self.origin);
        let right_distance = exterior(right_bounds, self.origin);
        let ordered = if left_distance < right_distance {
            [
                (left, left_distance, looked_left),
                (right, right_distance, looked_right),
            ]
        } else {
            [
                (right, right_distance, looked_right),
                (left, left_distance, looked_left),
            ]
        };
        for (child, distance, looked) in ordered {
            if !looked && distance < self.limit {
                self.visit(child);
            }
        }
    }
}

pub(super) fn any_within_sqrt_le<F: NativeFloat>(
    tree: &FloatLineDistanceTree<F>,
    origin: [F; 2],
    squared_limit: F,
    max_distance: f64,
) -> bool {
    !tree.nodes.is_empty() && any_visit(tree, origin, squared_limit, max_distance, 0)
}

fn any_visit<F: NativeFloat>(
    tree: &FloatLineDistanceTree<F>,
    origin: [F; 2],
    squared_limit: F,
    max_distance: f64,
    index: usize,
) -> bool {
    match tree.nodes[index].kind {
        NodeKind::Leaf(line) => {
            let [a, b] = tree.lines[line as usize];
            let distance_sq = distance_squared(a, b, origin).0;
            distance_sq < squared_limit && distance_sq.sqrt().into() <= max_distance
        }
        NodeKind::Inner(right_child) => {
            let left = index + 1;
            let right = right_child as usize;
            let left_bounds = tree.nodes[left].bounds;
            let right_bounds = tree.nodes[right].bounds;
            let left_in = contains(left_bounds, origin);
            if left_in && any_visit(tree, origin, squared_limit, max_distance, left) {
                return true;
            }
            let right_in = contains(right_bounds, origin);
            if right_in && any_visit(tree, origin, squared_limit, max_distance, right) {
                return true;
            }
            if !left_in
                && exterior(left_bounds, origin) < squared_limit
                && any_visit(tree, origin, squared_limit, max_distance, left)
            {
                return true;
            }
            !right_in
                && exterior(right_bounds, origin) < squared_limit
                && any_visit(tree, origin, squared_limit, max_distance, right)
        }
    }
}

#[inline]
fn contains<F: NativeFloat>(bounds: Bounds<F>, origin: [F; 2]) -> bool {
    bounds.min[0] <= origin[0]
        && origin[0] <= bounds.max[0]
        && bounds.min[1] <= origin[1]
        && origin[1] <= bounds.max[1]
}

#[inline]
fn exterior<F: NativeFloat>(bounds: Bounds<F>, origin: [F; 2]) -> F {
    let dx = if origin[0] < bounds.min[0] {
        bounds.min[0] - origin[0]
    } else if origin[0] > bounds.max[0] {
        origin[0] - bounds.max[0]
    } else {
        F::ZERO
    };
    let dy = if origin[1] < bounds.min[1] {
        bounds.min[1] - origin[1]
    } else if origin[1] > bounds.max[1] {
        origin[1] - bounds.max[1]
    } else {
        F::ZERO
    };
    dx * dx + dy * dy
}
