//! The CGAL `AABB_tree` closest-point query used by boundary smoothing: the
//! tree boxes and KD-tree hint points are built once from the initial mesh,
//! while triangle primitives read the moving mesh points.

use std::cmp::Ordering;

use super::projection::closest_point_on_triangle;

mod exact;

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
    nodes: Vec<Node>,
}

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
        Some(Self {
            faces: faces.to_vec(),
            reference_points,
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
        let mut hint = self.reference_points[0];
        for &point in &self.reference_points[1..] {
            if exact::compare_point_distances(query, point, hint) == Ordering::Less {
                hint = point;
            }
        }
        let mut best = hint;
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
            count => {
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
                let _ = count;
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

fn move_median_to_first<T: Copy>(
    a: &mut [T],
    first: usize,
    end: usize,
    lt: &impl Fn(T, T) -> bool,
) {
    let result = first;
    let x = first + 1;
    let mid = first + (end - first) / 2;
    let last = end - 1;
    if lt(a[x], a[mid]) {
        if lt(a[mid], a[last]) {
            a.swap(result, mid);
        } else if lt(a[x], a[last]) {
            a.swap(result, last);
        } else {
            a.swap(result, x);
        }
    } else if lt(a[x], a[last]) {
        a.swap(result, x);
    } else if lt(a[mid], a[last]) {
        a.swap(result, last);
    } else {
        a.swap(result, mid);
    }
}

fn unguarded_partition<T: Copy>(
    a: &mut [T],
    mut first: usize,
    mut last: usize,
    pivot: usize,
    lt: &impl Fn(T, T) -> bool,
) -> usize {
    loop {
        while lt(a[first], a[pivot]) {
            first += 1;
        }
        last -= 1;
        while lt(a[pivot], a[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        a.swap(first, last);
        first += 1;
    }
}

fn insertion_sort<T: Copy>(a: &mut [T], first: usize, last: usize, lt: &impl Fn(T, T) -> bool) {
    for i in first + 1..last {
        let val = a[i];
        let mut j = i;
        while j > first && lt(val, a[j - 1]) {
            a[j] = a[j - 1];
            j -= 1;
        }
        a[j] = val;
    }
}

fn adjust_heap<T: Copy>(
    a: &mut [T],
    (first, len): (usize, usize),
    mut hole: usize,
    value: T,
    lt: &impl Fn(T, T) -> bool,
) {
    let top = hole;
    let mut child = hole;
    while child < (len - 1) / 2 {
        child = 2 * (child + 1);
        if lt(a[first + child], a[first + child - 1]) {
            child -= 1;
        }
        a[first + hole] = a[first + child];
        hole = child;
    }
    if len.is_multiple_of(2) && child == (len - 2) / 2 {
        child = 2 * (child + 1);
        a[first + hole] = a[first + child - 1];
        hole = child - 1;
    }
    let mut parent = if hole > 0 { (hole - 1) / 2 } else { 0 };
    while hole > top && lt(a[first + parent], value) {
        a[first + hole] = a[first + parent];
        hole = parent;
        parent = if hole > 0 { (hole - 1) / 2 } else { 0 };
    }
    a[first + hole] = value;
}

fn heap_select<T: Copy>(
    a: &mut [T],
    first: usize,
    middle: usize,
    last: usize,
    lt: &impl Fn(T, T) -> bool,
) {
    let len = middle - first;
    if len >= 2 {
        let mut parent = (len - 2) / 2;
        loop {
            adjust_heap(a, (first, len), parent, a[first + parent], lt);
            if parent == 0 {
                break;
            }
            parent -= 1;
        }
    }
    for i in middle..last {
        if lt(a[i], a[first]) {
            let value = a[i];
            a[i] = a[first];
            adjust_heap(a, (first, len), 0, value, lt);
        }
    }
}

fn nth_element<T: Copy>(a: &mut [T], nth: usize, lt: &impl Fn(T, T) -> bool) {
    let mut first = 0usize;
    let mut last = a.len();
    if first == last || nth == last {
        return;
    }
    let mut depth = 2 * (usize::BITS - (last - first).leading_zeros() - 1);
    while last - first > 3 {
        if depth == 0 {
            heap_select(a, first, nth + 1, last, lt);
            a.swap(first, nth);
            return;
        }
        depth -= 1;
        move_median_to_first(a, first, last, lt);
        let cut = unguarded_partition(a, first + 1, last, first, lt);
        if cut <= nth {
            first = cut;
        } else {
            last = cut;
        }
    }
    insertion_sort(a, first, last, lt);
}
