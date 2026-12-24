//! Closest-point projector over the original mesh triangles
//! (`Mesh_projection_functor`, `repair_self_intersections.h:1067-1095`).
use super::geom::{self, Point};
use super::mesh::Mesh;
use super::project::closest_point_on_triangle;

enum Child {
    Node(usize),
    Prim(usize),
}

struct Node {
    bounds: (Point, Point),
    left: Child,
    right: Child,
}

pub(super) struct Projector {
    triangles: Vec<[Point; 3]>,
    boxes: Vec<(Point, Point)>,
    nodes: Vec<Node>,
    root: Option<Child>,
}

impl Projector {
    pub(super) fn new(mesh: &Mesh) -> Self {
        let triangles: Vec<[Point; 3]> = mesh
            .live_faces()
            .into_iter()
            .map(|f| {
                let h = mesh.halfedge(f);
                [
                    mesh.points[mesh.target(h)],
                    mesh.points[mesh.target(mesh.next(h))],
                    mesh.points[mesh.source(h)],
                ]
            })
            .collect();
        let boxes: Vec<(Point, Point)> = triangles.iter().map(triangle_box).collect();
        let mut order: Vec<usize> = (0..triangles.len()).collect();
        let mut projector = Self {
            triangles,
            boxes,
            nodes: Vec::new(),
            root: None,
        };
        if order.len() == 1 {
            projector.root = Some(Child::Prim(order[0]));
        } else if !order.is_empty() {
            projector.root = Some(projector.expand(&mut order));
        }
        projector
    }

    fn expand(&mut self, order: &mut [usize]) -> Child {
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
        let triangles = &self.triangles;
        nth_element(order, mid, &|a: usize, b: usize| {
            triangles[a][0][axis]
                .partial_cmp(&triangles[b][0][axis])
                .is_some_and(|o| o == std::cmp::Ordering::Less)
        });
        let left = if range <= 3 {
            Child::Prim(order[0])
        } else {
            self.expand(&mut order[..mid])
        };
        let right = match range {
            2 => Child::Prim(order[1]),
            3 => self.expand(&mut order[1..]),
            _ => self.expand(&mut order[mid..]),
        };
        let id = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            left,
            right,
        });
        Child::Node(id)
    }

    pub(super) fn closest_point(&self, query: Point) -> Point {
        let Some(root) = &self.root else {
            return query;
        };
        let mut best = Best {
            point: query,
            dist: f64::INFINITY,
        };
        self.visit(root, query, &mut best);
        best.point
    }

    fn visit(&self, child: &Child, query: Point, best: &mut Best) {
        match child {
            Child::Prim(idx) => self.consider(*idx, query, best),
            Child::Node(id) => {
                let node = &self.nodes[*id];
                if box_distance(query, node.bounds) > best.dist * (1.0 + 1e-12) + 1e-300 {
                    return;
                }
                self.visit(&node.left, query, best);
                if box_distance(query, node.bounds) <= best.dist * (1.0 + 1e-12) + 1e-300 {
                    self.visit(&node.right, query, best);
                }
            }
        }
    }

    fn consider(&self, idx: usize, query: Point, best: &mut Best) {
        let tri = self.triangles[idx];
        let p = closest_point_on_triangle(query, tri[0], tri[1], tri[2]);
        let d = geom::squared_distance(query, p);
        if d < best.dist || (d == best.dist && p != best.point) {
            best.dist = d;
            best.point = p;
        }
    }
}

struct Best {
    point: Point,
    dist: f64,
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

fn triangle_box(t: &[Point; 3]) -> (Point, Point) {
    let mut lo = t[0];
    let mut hi = t[0];
    for p in &t[1..] {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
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
