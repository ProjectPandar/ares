//! CGAL `Kd_tree<Search_traits_3>` build and fuzzy search
//! (`Kd_tree.h`, `Kd_tree_node.h`, `Point_container.h`, `Splitters.h`).

use super::Point;
use super::distance_squared;

type Rect = ([f64; 3], [f64; 3]);

struct Node {
    range: Option<(usize, usize)>,
    children: Option<(usize, usize)>,
    cut_dim: usize,
    lower_bounds: (f64, f64),
    upper_bounds: (f64, f64),
}

pub(super) struct KdTree {
    points: Vec<Point>,
    order: Vec<usize>,
    nodes: Vec<Node>,
    bounds: Rect,
    root: usize,
}

const BUCKET_SIZE: usize = 10;

fn rect_of(points: &[Point], order: &[usize]) -> Rect {
    let first = points[order[0]];
    let mut lo = first;
    let mut hi = first;
    for &index in &order[1..] {
        let p = points[index];
        for axis in 0..3 {
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    (lo, hi)
}

fn max_span_coord((lo, hi): Rect) -> usize {
    let mut best = 0;
    let mut span = hi[0] - lo[0];
    for axis in 1..3 {
        let current = hi[axis] - lo[axis];
        if span < current {
            span = current;
            best = axis;
        }
    }
    best
}

fn tight_spread((lo, hi): Rect) -> f64 {
    (0..3)
        .map(|axis| hi[axis] - lo[axis])
        .fold(0.0f64, f64::max)
}

fn partition(order: &mut [usize], mut pred: impl FnMut(usize) -> bool) -> usize {
    let len = order.len();
    if len == 0 {
        return 0;
    }
    let mut first = 0usize;
    let mut last = len;
    loop {
        loop {
            if first == last {
                return first;
            }
            if pred(order[first]) {
                first += 1;
            } else {
                break;
            }
        }
        last -= 1;
        loop {
            if first == last {
                return first;
            }
            if !pred(order[last]) {
                last -= 1;
            } else {
                break;
            }
        }
        order.swap(first, last);
        first += 1;
    }
}

fn first_min(points: &[Point], order: &[usize], start: usize, end: usize, axis: usize) -> usize {
    let mut best = start;
    for i in start + 1..end {
        if points[order[i]][axis] < points[order[best]][axis] {
            best = i;
        }
    }
    best
}

fn first_max(points: &[Point], order: &[usize], start: usize, end: usize, axis: usize) -> usize {
    let mut best = start;
    for i in start..end {
        if points[order[best]][axis] < points[order[i]][axis] {
            best = i;
        }
    }
    best
}

impl KdTree {
    pub(super) fn new(points: Vec<Point>) -> Self {
        let mut order: Vec<usize> = (0..points.len()).collect();
        let bounds = rect_of(&points, &order);
        let mut tree = Self {
            points,
            order: Vec::new(),
            nodes: Vec::new(),
            bounds,
            root: 0,
        };
        if order.len() <= BUCKET_SIZE || tight_spread(bounds) == 0.0 {
            tree.order = order;
            tree.nodes.push(Node {
                range: Some((0, tree.order.len())),
                children: None,
                cut_dim: 0,
                lower_bounds: (0.0, 0.0),
                upper_bounds: (0.0, 0.0),
            });
            return tree;
        }
        let len = order.len();
        let root = tree.build(&mut order, (0, len), bounds, bounds);
        tree.order = order;
        tree.root = root;
        tree
    }

    fn build(
        &mut self,
        order: &mut [usize],
        (start, end): (usize, usize),
        bbox: Rect,
        tbox: Rect,
    ) -> usize {
        let mut cut_dim = max_span_coord(bbox);
        let mut cutting = if tbox.0[cut_dim] != tbox.1[cut_dim] {
            (bbox.1[cut_dim] + bbox.0[cut_dim]) / 2.0
        } else {
            cut_dim = max_span_coord(tbox);
            (tbox.1[cut_dim] + tbox.0[cut_dim]) / 2.0
        };
        let tight_lo = tbox.0[cut_dim];
        let tight_hi = tbox.1[cut_dim];
        if tight_hi <= cutting {
            cutting = tight_hi;
        }
        if tight_lo >= cutting {
            cutting = tight_lo;
        }
        let points = &self.points;
        let relative = partition(&mut order[start..end], |i| points[i][cut_dim] < cutting);
        let mut split = start + relative;
        if split == start {
            let minelt = first_min(points, order, start, end, cut_dim);
            if minelt != split {
                order.swap(minelt, split);
            }
            cutting = points[order[split]][cut_dim];
            split += 1;
        }
        if split == end {
            split -= 1;
            let maxelt = first_max(points, order, start, end, cut_dim);
            if maxelt != split {
                order.swap(maxelt, split);
            }
            cutting = points[order[split]][cut_dim];
        }
        let lower_range = (start, split);
        let upper_range = (split, end);
        let lower_tight = rect_of(&self.points, &order[lower_range.0..lower_range.1]);
        let upper_tight = rect_of(&self.points, &order[upper_range.0..upper_range.1]);
        let mut lower_bbox = bbox;
        lower_bbox.1[cut_dim] = cutting;
        let mut upper_bbox = bbox;
        upper_bbox.0[cut_dim] = cutting;
        let lower = if split - start > BUCKET_SIZE && tight_spread(lower_tight) != 0.0 {
            self.build(order, lower_range, lower_bbox, lower_tight)
        } else {
            self.leaf(lower_range)
        };
        let upper = if end - split > BUCKET_SIZE && tight_spread(upper_tight) != 0.0 {
            self.build(order, upper_range, upper_bbox, upper_tight)
        } else {
            self.leaf(upper_range)
        };
        let id = self.nodes.len();
        self.nodes.push(Node {
            range: None,
            children: Some((lower, upper)),
            cut_dim,
            lower_bounds: (lower_tight.0[cut_dim], lower_tight.1[cut_dim]),
            upper_bounds: (upper_tight.0[cut_dim], upper_tight.1[cut_dim]),
        });
        id
    }

    fn leaf(&mut self, range: (usize, usize)) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            range: Some(range),
            children: None,
            cut_dim: 0,
            lower_bounds: (0.0, 0.0),
            upper_bounds: (0.0, 0.0),
        });
        id
    }

    pub(super) fn search(&self, center: Point, radius: f64) -> Vec<usize> {
        let squared = radius * radius;
        let mut out = Vec::new();
        self.search_node(self.root, (self.bounds, center, squared), &mut out);
        out
    }

    fn search_node(
        &self,
        id: usize,
        (mut bounds, center, squared): (Rect, Point, f64),
        out: &mut Vec<usize>,
    ) {
        let node = &self.nodes[id];
        if let Some((start, end)) = node.range {
            out.extend(
                self.order[start..end]
                    .iter()
                    .copied()
                    .filter(|&index| distance_squared(center, self.points[index]) <= squared),
            );
            return;
        }
        let (lower, upper) = node.children.unwrap();
        let mut upper_bounds = bounds;
        bounds.0[node.cut_dim] = node.lower_bounds.0;
        bounds.1[node.cut_dim] = node.lower_bounds.1;
        upper_bounds.0[node.cut_dim] = node.upper_bounds.0;
        upper_bounds.1[node.cut_dim] = node.upper_bounds.1;
        if outer_contains(center, bounds, squared) {
            self.tree_items(lower, out);
        } else if inner_intersects(center, bounds, squared) {
            self.search_node(lower, (bounds, center, squared), out);
        }
        if outer_contains(center, upper_bounds, squared) {
            self.tree_items(upper, out);
        } else if inner_intersects(center, upper_bounds, squared) {
            self.search_node(upper, (upper_bounds, center, squared), out);
        }
    }

    fn tree_items(&self, id: usize, out: &mut Vec<usize>) {
        let node = &self.nodes[id];
        if let Some((start, end)) = node.range {
            out.extend_from_slice(&self.order[start..end]);
            return;
        }
        let (lower, upper) = node.children.unwrap();
        self.tree_items(lower, out);
        self.tree_items(upper, out);
    }
}

fn inner_intersects(center: Point, (lo, hi): Rect, squared: f64) -> bool {
    let mut distance = 0.0;
    for axis in 0..3 {
        if distance > squared {
            break;
        }
        let delta = if center[axis] < lo[axis] {
            lo[axis] - center[axis]
        } else if center[axis] > hi[axis] {
            center[axis] - hi[axis]
        } else {
            0.0
        };
        distance += delta * delta;
    }
    distance <= squared
}

fn outer_contains(center: Point, (lo, hi): Rect, squared: f64) -> bool {
    let mut distance = 0.0;
    for axis in 0..3 {
        if distance > squared {
            break;
        }
        let midpoint = (lo[axis] + hi[axis]) / 2.0;
        let delta = if center[axis] <= midpoint {
            hi[axis] - center[axis]
        } else {
            center[axis] - lo[axis]
        };
        distance += delta * delta;
    }
    distance <= squared
}
