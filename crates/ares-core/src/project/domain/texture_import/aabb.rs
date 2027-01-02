//! The CGAL `AABB_tree` closest-point query used by boundary smoothing: the
//! tree boxes and KD-tree hint points are built once from the initial mesh,
//! while triangle primitives read the moving mesh points.

use std::cmp::Ordering;

use super::projection::closest_point_on_triangle;

mod exact;
mod ordering;

use ordering::{bounds_distance, nth_element, squared_distance};

#[derive(Clone, Copy)]
struct Bounds {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Clone)]
enum Child {
    Node(usize),
    Primitive(usize),
}

#[derive(Clone)]
struct Node {
    bounds: Bounds,
    count: usize,
    left: Child,
    right: Child,
}

pub(super) struct AabbTree {
    faces: Vec<[u32; 3]>,
    reference_points: Vec<[f64; 3]>,
    reference_tree: ReferenceTree,
    nodes: Vec<Node>,
}

struct ReferenceTree {
    indices: Vec<usize>,
    nodes: Vec<ReferenceNode>,
}

struct ReferenceNode {
    bounds: Bounds,
    left: usize,
    right: usize,
    start: usize,
    end: usize,
}

const REFERENCE_LEAF: usize = 8;

impl AabbTree {
    pub(super) fn build(points: &[[f64; 3]], faces: &[[u32; 3]]) -> Option<Self> {
        if faces.is_empty() {
            return None;
        }
        let reference_points: Vec<[f64; 3]> =
            faces.iter().map(|face| points[face[0] as usize]).collect();
        let mut primitives: Vec<usize> = (0..faces.len()).collect();
        let mut nodes = Vec::new();
        if faces.len() > 1 {
            expand(
                &mut nodes,
                &mut primitives,
                points,
                faces,
                &reference_points,
            );
        }
        let reference_tree = ReferenceTree::build(&reference_points);
        Some(Self {
            faces: faces.to_vec(),
            reference_points,
            reference_tree,
            nodes,
        })
    }

    pub(super) fn closest_point(&self, query: [f64; 3], points: &[[f64; 3]]) -> [f64; 3] {
        if self.nodes.is_empty() {
            return closest_point_on_triangle(
                query,
                points[self.faces[0][0] as usize],
                points[self.faces[0][1] as usize],
                points[self.faces[0][2] as usize],
            );
        }
        let mut best = self
            .reference_tree
            .closest_reference(query, &self.reference_points);
        self.traverse(0, query, points, &mut best);
        best
    }

    fn traverse(
        &self,
        node_index: usize,
        query: [f64; 3],
        points: &[[f64; 3]],
        best: &mut [f64; 3],
    ) {
        let node = &self.nodes[node_index];
        match node.count {
            2 => {
                self.intersect_child(&node.left, query, points, best);
                self.intersect_child(&node.right, query, points, best);
            }
            3 => {
                self.intersect_child(&node.left, query, points, best);
                if let Child::Node(right) = node.right
                    && self.node_intersects(right, query, *best)
                {
                    self.traverse(right, query, points, best);
                }
            }
            _ => {
                if let Child::Node(left) = node.left
                    && self.node_intersects(left, query, *best)
                {
                    self.traverse(left, query, points, best);
                }
                if let Child::Node(right) = node.right
                    && self.node_intersects(right, query, *best)
                {
                    self.traverse(right, query, points, best);
                }
            }
        }
    }

    fn intersect_child(
        &self,
        child: &Child,
        query: [f64; 3],
        points: &[[f64; 3]],
        best: &mut [f64; 3],
    ) {
        match child {
            Child::Primitive(index) => {
                let face = self.faces[*index];
                let candidate = closest_point_on_triangle(
                    query,
                    points[face[0] as usize],
                    points[face[1] as usize],
                    points[face[2] as usize],
                );
                if exact::compare_point_distances(query, candidate, *best) != Ordering::Greater
                    && candidate != *best
                {
                    *best = candidate;
                }
            }
            Child::Node(node_index) => {
                if self.node_intersects(*node_index, query, *best) {
                    self.traverse(*node_index, query, points, best);
                }
            }
        }
    }

    fn node_intersects(&self, node_index: usize, query: [f64; 3], best: [f64; 3]) -> bool {
        let bounds = self.nodes[node_index].bounds;
        let dx = query[0] - best[0];
        let dy = query[1] - best[1];
        let dz = query[2] - best[2];
        let squared_radius = (dx * dx + dy * dy) + dz * dz;
        let mut distance = 0.0;
        for (axis, &coordinate) in query.iter().enumerate() {
            let d = if coordinate < bounds.min[axis] {
                bounds.min[axis] - coordinate
            } else if coordinate > bounds.max[axis] {
                coordinate - bounds.max[axis]
            } else {
                continue;
            };
            let d = d * d;
            if d > squared_radius {
                return false;
            }
            distance += d;
        }
        distance <= squared_radius
    }
}

impl ReferenceTree {
    fn build(points: &[[f64; 3]]) -> Self {
        let mut indices: Vec<usize> = (0..points.len()).collect();
        let mut nodes = Vec::new();
        if !points.is_empty() {
            Self::build_node(points, &mut indices, &mut nodes, 0, points.len());
        }

        Self { indices, nodes }
    }

    fn build_node(
        points: &[[f64; 3]],
        indices: &mut [usize],
        nodes: &mut Vec<ReferenceNode>,
        start: usize,
        end: usize,
    ) -> usize {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &index in &indices[start..end] {
            let point = points[index];
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let node_index = nodes.len();
        nodes.push(ReferenceNode {
            bounds: Bounds { min, max },
            left: usize::MAX,
            right: usize::MAX,
            start,
            end,
        });
        if end - start > REFERENCE_LEAF {
            let axis = longest_axis(Bounds { min, max });
            let mid = start + (end - start) / 2;
            nth_element(&mut indices[start..end], mid - start, &|left, right| {
                points[left][axis] < points[right][axis]
            });
            let left = Self::build_node(points, indices, nodes, start, mid);
            let right = Self::build_node(points, indices, nodes, mid, end);
            nodes[node_index].left = left;
            nodes[node_index].right = right;
        }
        node_index
    }

    fn closest_reference(&self, query: [f64; 3], points: &[[f64; 3]]) -> [f64; 3] {
        if self.nodes.is_empty() {
            return [0.0; 3];
        }
        let first = self.indices[0];
        let mut best = ReferenceBest {
            point: points[first],
            index: first,
            distance: squared_distance(query, points[first]),
        };
        let mut stack = vec![0usize];
        while let Some(node_index) = stack.pop() {
            let node = &self.nodes[node_index];
            let lower = bounds_distance(query, node.bounds);
            if lower > best.distance && lower > best.distance * (1.0 + 1e-12) + 1e-300 {
                continue;
            }
            if node.left == usize::MAX {
                consider_leaf(
                    &self.indices[node.start..node.end],
                    query,
                    points,
                    &mut best,
                );
                continue;
            }
            let left = bounds_distance(query, self.nodes[node.left].bounds);
            let right = bounds_distance(query, self.nodes[node.right].bounds);
            let (near, far) = if left <= right {
                (node.left, node.right)
            } else {
                (node.right, node.left)
            };
            stack.push(far);
            stack.push(near);
        }
        best.point
    }
}

struct ReferenceBest {
    point: [f64; 3],
    index: usize,
    distance: f64,
}

impl ReferenceBest {
    fn consider(&mut self, query: [f64; 3], point: [f64; 3], index: usize) {
        match exact::compare_point_distances(query, point, self.point) {
            Ordering::Less => {
                self.point = point;
                self.index = index;
                self.distance = squared_distance(query, point);
            }
            Ordering::Equal if index < self.index => {
                self.point = point;
                self.index = index;
            }
            _ => {}
        }
    }
}

fn consider_leaf(
    indices: &[usize],
    query: [f64; 3],
    points: &[[f64; 3]],
    best: &mut ReferenceBest,
) {
    for &index in indices {
        best.consider(query, points[index], index);
    }
}

fn expand(
    nodes: &mut Vec<Node>,
    primitives: &mut [usize],
    points: &[[f64; 3]],
    faces: &[[u32; 3]],
    reference_points: &[[f64; 3]],
) -> usize {
    let bounds = compute_bounds(primitives, points, faces);
    let index = nodes.len();
    let range = primitives.len();
    nodes.push(Node {
        bounds,
        count: range,
        left: Child::Primitive(primitives[0]),
        right: Child::Primitive(primitives[0]),
    });
    let axis = longest_axis(bounds);
    let middle = range / 2;
    nth_element(primitives, middle, &|left, right| {
        reference_points[left][axis] < reference_points[right][axis]
    });
    match range {
        2 => {
            nodes[index].left = Child::Primitive(primitives[0]);
            nodes[index].right = Child::Primitive(primitives[1]);
        }
        3 => {
            nodes[index].left = Child::Primitive(primitives[0]);
            let right = expand(nodes, &mut primitives[1..], points, faces, reference_points);
            nodes[index].right = Child::Node(right);
        }
        _ => {
            let left = expand(
                nodes,
                &mut primitives[..middle],
                points,
                faces,
                reference_points,
            );
            let right = expand(
                nodes,
                &mut primitives[middle..],
                points,
                faces,
                reference_points,
            );
            nodes[index].left = Child::Node(left);
            nodes[index].right = Child::Node(right);
        }
    }
    index
}

fn compute_bounds(primitives: &[usize], points: &[[f64; 3]], faces: &[[u32; 3]]) -> Bounds {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for &primitive in primitives {
        for &vertex in &faces[primitive] {
            let point = points[vertex as usize];
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
    }
    Bounds { min, max }
}

fn longest_axis(bounds: Bounds) -> usize {
    let dx = bounds.max[0] - bounds.min[0];
    let dy = bounds.max[1] - bounds.min[1];
    let dz = bounds.max[2] - bounds.min[2];
    if dx >= dy && dx >= dz {
        0
    } else if dy >= dz {
        1
    } else {
        2
    }
}
