//! CGAL `AABB_tree` build and traversal order (`AABB_tree.h`, `AABB_node.h`,
//! `AABB_traits_3.h`).
use super::select::nth_element;

pub(super) type Point = [f64; 3];

pub(super) enum Child {
    Node(usize),
    Prim(usize),
}

struct Node {
    bounds: (Point, Point),
    left: Child,
    right: Child,
}

pub(super) struct AabbTree {
    boxes: Vec<(Point, Point)>,
    nodes: Vec<Node>,
    root: Option<Child>,
}

pub(super) trait Visitor {
    fn leaf(&mut self, index: usize);
    fn enter(&mut self, distance: f64, farthest: f64) -> bool;
    fn after_left(&mut self, distance: f64) -> bool;
    fn child_checks(&self, range: usize) -> (bool, bool);
}

impl AabbTree {
    pub(super) fn new(boxes: Vec<(Point, Point)>, key: impl Fn(usize, usize) -> f64) -> Self {
        let mut order: Vec<usize> = (0..boxes.len()).collect();
        let mut tree = Self {
            boxes,
            nodes: Vec::new(),
            root: None,
        };
        if order.len() == 1 {
            tree.root = Some(Child::Prim(order[0]));
        } else if !order.is_empty() {
            tree.root = Some(tree.expand(&mut order, &key));
        }
        tree
    }

    fn expand(&mut self, order: &mut [usize], key: &impl Fn(usize, usize) -> f64) -> Child {
        let range = order.len();
        let mut bounds = self.boxes[order[0]];
        for &i in &order[1..] {
            let b = self.boxes[i];
            for k in 0..3 {
                bounds.0[k] = bounds.0[k].min(b.0[k]);
                bounds.1[k] = bounds.1[k].max(b.1[k]);
            }
        }
        let axis = longest_axis(bounds);
        let mid = range / 2;
        nth_element(order, mid, &|a: usize, b: usize| {
            key(a, axis)
                .partial_cmp(&key(b, axis))
                .is_some_and(|o| o == std::cmp::Ordering::Less)
        });
        let left = if range <= 3 {
            Child::Prim(order[0])
        } else {
            self.expand(&mut order[..mid], key)
        };
        let right = match range {
            2 => Child::Prim(order[1]),
            3 => self.expand(&mut order[1..], key),
            _ => self.expand(&mut order[mid..], key),
        };
        let id = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            left,
            right,
        });
        Child::Node(id)
    }

    pub(super) fn traverse(&self, query: Point, visitor: &mut impl Visitor) {
        let Some(root) = &self.root else {
            return;
        };
        self.visit(root, true, query, visitor);
    }

    fn visit(&self, child: &Child, check_bound: bool, query: Point, visitor: &mut impl Visitor) {
        match child {
            Child::Prim(index) => visitor.leaf(*index),
            Child::Node(id) => {
                let node = &self.nodes[*id];
                let distance = box_distance(query, node.bounds);
                let farthest = box_distance_max(query, node.bounds);
                if check_bound && !visitor.enter(distance, farthest) {
                    return;
                }
                let (left_check, right_check) = visitor.child_checks(node_range(node));
                self.visit(&node.left, left_check, query, visitor);
                if visitor.after_left(distance) {
                    self.visit(&node.right, right_check, query, visitor);
                }
            }
        }
    }
}

fn node_range(node: &Node) -> usize {
    match (&node.left, &node.right) {
        (Child::Prim(_), Child::Prim(_)) => 2,
        (Child::Prim(_), Child::Node(_)) => 3,
        _ => 4,
    }
}

pub(super) fn segment_bounds(a: Point, b: Point) -> (Point, Point) {
    let mut lo = a;
    let mut hi = a;
    for k in 0..3 {
        lo[k] = lo[k].min(b[k]);
        hi[k] = hi[k].max(b[k]);
    }
    (lo, hi)
}

pub(super) fn point_bounds(points: &[Point]) -> (Point, Point) {
    let mut lo = points[0];
    let mut hi = points[0];
    for p in &points[1..] {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

fn longest_axis((lo, hi): (Point, Point)) -> usize {
    let dx = hi[0] - lo[0];
    let dy = hi[1] - lo[1];
    let dz = hi[2] - lo[2];
    if dx >= dy {
        if dx >= dz { 0 } else { 2 }
    } else if dy >= dz {
        1
    } else {
        2
    }
}

fn box_distance_max(q: Point, (lo, hi): (Point, Point)) -> f64 {
    let mut sum = 0.0;
    for k in 0..3 {
        let mid = (lo[k] + hi[k]) * 0.5;
        let d = if q[k] < mid {
            hi[k] - q[k]
        } else {
            q[k] - lo[k]
        };
        sum += d * d;
    }
    sum
}

fn box_distance(q: Point, (lo, hi): (Point, Point)) -> f64 {
    let mut sum = 0.0;
    for k in 0..3 {
        let d = if q[k] < lo[k] {
            lo[k] - q[k]
        } else if q[k] > hi[k] {
            q[k] - hi[k]
        } else {
            0.0
        };
        sum += d * d;
    }
    sum
}
