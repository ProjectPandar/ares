// Precomputed edge geometry and dense 2D AABB tree for immutable seam contours.

use super::geometry::{Foot, SmallNormals, distance, dot, sub};

const DIRECT_EDGE_THRESHOLD: usize = 24;
const LEAF_CAPACITY: usize = 4;

#[derive(Clone, Copy)]
pub(super) struct ContourEdge {
    pub(super) index: u32,
    pub(super) a: [f64; 2],
    pub(super) b: [f64; 2],
    pub(super) delta: [f64; 2],
    pub(super) length2: f64,
    pub(super) normal: [f64; 2],
    pub(super) min: [f64; 2],
    pub(super) max: [f64; 2],
}

#[derive(Clone, Copy)]
struct EdgeNode {
    min: [f64; 2],
    max: [f64; 2],
    offset: u32,
    count: u32,
}

#[derive(Default)]
pub(in crate::project_slice::seam_placement::alignment) struct EdgeIndex {
    edges: Vec<ContourEdge>,
    nodes: Vec<EdgeNode>,
}

struct ClosestState<'a> {
    point: [f64; 2],
    source_normals: Option<&'a [[f64; 2]]>,
    normal_cosine: f64,
    best_point: [f64; 2],
    best_dist: f64,
    best_idx: u32,
    prune_sq: f64,
    stack: [(u32, f64); 64],
    stack_len: usize,
}

impl<'a> ClosestState<'a> {
    fn new(point: [f64; 2], source_normals: Option<&'a [[f64; 2]]>, normal_cosine: f64) -> Self {
        Self {
            point,
            source_normals,
            normal_cosine,
            best_point: [0.0; 2],
            best_dist: f64::INFINITY,
            best_idx: u32::MAX,
            prune_sq: f64::INFINITY,
            stack: [(0, 0.0); 64],
            stack_len: 0,
        }
    }

    fn push(&mut self, idx: u32, dist_sq: f64) {
        self.stack[self.stack_len] = (idx, dist_sq);
        self.stack_len += 1;
    }

    fn pop_next(&mut self) -> Option<usize> {
        while self.stack_len > 0 {
            self.stack_len -= 1;
            let (idx, d_sq) = self.stack[self.stack_len];
            if d_sq <= self.prune_sq {
                return Some(idx as usize);
            }
        }
        None
    }

    fn consider(&mut self, edge: &ContourEdge) {
        if let Some(normals) = self.source_normals
            && (edge.length2 <= 1e-18
                || !normals
                    .iter()
                    .any(|&n| dot(n, edge.normal) >= self.normal_cosine))
        {
            return;
        }
        let t = if edge.length2 > 0.0 {
            (dot(sub(self.point, edge.a), edge.delta) / edge.length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let foot = [edge.a[0] + t * edge.delta[0], edge.a[1] + t * edge.delta[1]];
        let dist = distance(foot, self.point);
        if dist < self.best_dist || (dist == self.best_dist && edge.index < self.best_idx) {
            self.best_dist = dist;
            self.best_idx = edge.index;
            self.best_point = foot;
            let pad = dist * (1.0 + 1e-12) + 1e-15;
            self.prune_sq = pad * pad;
        }
    }
}

impl EdgeIndex {
    pub(super) fn build(points: &[[f64; 2]], hole: bool) -> Self {
        let n = points.len();
        if n == 0 {
            return Self::default();
        }
        let sign = if hole { -1.0 } else { 1.0 };
        let mut raw_edges = Vec::with_capacity(n);
        for (index, &a) in points.iter().enumerate() {
            let b = points[(index + 1) % n];
            let delta = sub(b, a);
            let length2 = dot(delta, delta);
            let normal = if length2 > 1e-18 {
                let length = length2.sqrt();
                [sign * (delta[1] / length), sign * (-delta[0] / length)]
            } else {
                [0.0, 0.0]
            };
            raw_edges.push(ContourEdge {
                index: index as u32,
                a,
                b,
                delta,
                length2,
                normal,
                min: [a[0].min(b[0]), a[1].min(b[1])],
                max: [a[0].max(b[0]), a[1].max(b[1])],
            });
        }
        if raw_edges.len() <= DIRECT_EDGE_THRESHOLD {
            return Self {
                edges: raw_edges,
                nodes: Vec::new(),
            };
        }
        let mut nodes = Vec::with_capacity((raw_edges.len() / 2 + 2) * 2);
        let mut ordered = Vec::with_capacity(raw_edges.len());
        build_bvh(&mut nodes, &mut ordered, &mut raw_edges);
        Self {
            edges: ordered,
            nodes,
        }
    }

    pub(super) fn normals_at(&self, point: [f64; 2]) -> SmallNormals {
        const REACH: f64 = 1.01e-6;
        let mut out = SmallNormals::new();
        let qmin = [point[0] - REACH, point[1] - REACH];
        let qmax = [point[0] + REACH, point[1] + REACH];
        let _ = self.any_in_box(qmin, qmax, |edge| {
            maybe_push_normal(edge, point, &mut out);
            false
        });
        out
    }

    pub(super) fn within_distance(&self, point: [f64; 2], limit: f64) -> bool {
        let pad = limit * (1.0 + 1e-12) + 1e-15;
        let qmin = [point[0] - pad, point[1] - pad];
        let qmax = [point[0] + pad, point[1] + pad];
        self.any_in_box(qmin, qmax, |edge| {
            if distance(edge.a, point) <= limit {
                return true;
            }
            let t = if edge.length2 > 0.0 {
                (dot(sub(point, edge.a), edge.delta) / edge.length2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let foot = [edge.a[0] + t * edge.delta[0], edge.a[1] + t * edge.delta[1]];
            distance(foot, point) <= limit
        })
    }

    pub(super) fn ray_parity(&self, point: [f64; 2]) -> bool {
        if self.nodes.is_empty() {
            return slice_ray_parity(&self.edges, point);
        }
        let mut inside = false;
        let mut stack = [0_u32; 64];
        let mut len = 1_usize;
        while len > 0 {
            len -= 1;
            let cur = stack[len] as usize;
            let node = &self.nodes[cur];
            if point[1] < node.min[1] || point[1] > node.max[1] {
                continue;
            }
            if node.count > 0 {
                let start = node.offset as usize;
                inside ^= slice_ray_parity(&self.edges[start..start + node.count as usize], point);
            } else {
                stack[len] = node.offset;
                stack[len + 1] = (cur + 1) as u32;
                len += 2;
            }
        }
        inside
    }

    pub(super) fn closest_compatible(
        &self,
        point: [f64; 2],
        source_normals: Option<&[[f64; 2]]>,
        normal_cosine: f64,
    ) -> Foot {
        let mut state = ClosestState::new(point, source_normals, normal_cosine);
        if self.nodes.is_empty() {
            for edge in &self.edges {
                state.consider(edge);
            }
            return Foot {
                point: state.best_point,
                distance: state.best_dist,
            };
        }

        let mut cur = 0_usize;
        loop {
            if let Some(child) = self.step_closest_node(cur, &mut state) {
                cur = child;
            } else if let Some(popped) = state.pop_next() {
                cur = popped;
            } else {
                break;
            }
        }
        Foot {
            point: state.best_point,
            distance: state.best_dist,
        }
    }

    fn step_closest_node(&self, cur: usize, state: &mut ClosestState<'_>) -> Option<usize> {
        let node = &self.nodes[cur];
        if node.count > 0 {
            let start = node.offset as usize;
            for edge in &self.edges[start..start + node.count as usize] {
                state.consider(edge);
            }
            return None;
        }
        let left = cur + 1;
        let right = node.offset as usize;
        let dl = box_dist_sq(&self.nodes[left], state.point);
        let dr = box_dist_sq(&self.nodes[right], state.point);
        let (first, df, second, ds) = order_children((left, dl), (right, dr));
        if df > state.prune_sq {
            return None;
        }
        if ds <= state.prune_sq {
            state.push(second as u32, ds);
        }
        Some(first)
    }

    fn any_in_box(
        &self,
        qmin: [f64; 2],
        qmax: [f64; 2],
        mut f: impl FnMut(&ContourEdge) -> bool,
    ) -> bool {
        if self.nodes.is_empty() {
            return slice_any_in_box(&self.edges, qmin, qmax, &mut f);
        }
        let mut stack = [0_u32; 64];
        let mut len = 1_usize;
        while len > 0 {
            len -= 1;
            let cur = stack[len] as usize;
            let node = &self.nodes[cur];
            if !boxes_intersect(node.min, node.max, qmin, qmax) {
                continue;
            }
            if node.count == 0 {
                stack[len] = node.offset;
                stack[len + 1] = (cur + 1) as u32;
                len += 2;
                continue;
            }
            let start = node.offset as usize;
            if slice_any_in_box(
                &self.edges[start..start + node.count as usize],
                qmin,
                qmax,
                &mut f,
            ) {
                return true;
            }
        }
        false
    }
}

fn maybe_push_normal(edge: &ContourEdge, point: [f64; 2], out: &mut SmallNormals) {
    if edge.length2 <= 1e-18 {
        return;
    }
    let t = (dot(sub(point, edge.a), edge.delta) / edge.length2).clamp(0.0, 1.0);
    let foot = [edge.a[0] + t * edge.delta[0], edge.a[1] + t * edge.delta[1]];
    if distance(foot, point) <= 1e-6 {
        out.push(edge.normal);
    }
}

fn slice_ray_parity(edges: &[ContourEdge], point: [f64; 2]) -> bool {
    let mut parity = false;
    for edge in edges {
        if (edge.a[1] > point[1]) != (edge.b[1] > point[1])
            && point[0]
                < edge.a[0]
                    + (point[1] - edge.a[1]) * (edge.b[0] - edge.a[0]) / (edge.b[1] - edge.a[1])
        {
            parity = !parity;
        }
    }
    parity
}

#[inline]
fn order_children((left, dl): (usize, f64), (right, dr): (usize, f64)) -> (usize, f64, usize, f64) {
    if dl <= dr {
        (left, dl, right, dr)
    } else {
        (right, dr, left, dl)
    }
}

#[inline]
fn boxes_intersect(amin: [f64; 2], amax: [f64; 2], bmin: [f64; 2], bmax: [f64; 2]) -> bool {
    amin[0] <= bmax[0] && amax[0] >= bmin[0] && amin[1] <= bmax[1] && amax[1] >= bmin[1]
}

fn slice_any_in_box(
    edges: &[ContourEdge],
    qmin: [f64; 2],
    qmax: [f64; 2],
    f: &mut impl FnMut(&ContourEdge) -> bool,
) -> bool {
    edges
        .iter()
        .any(|edge| boxes_intersect(edge.min, edge.max, qmin, qmax) && f(edge))
}

fn build_bvh(nodes: &mut Vec<EdgeNode>, out: &mut Vec<ContourEdge>, slice: &mut [ContourEdge]) {
    let mut min = slice[0].min;
    let mut max = slice[0].max;
    for item in &slice[1..] {
        min[0] = min[0].min(item.min[0]);
        min[1] = min[1].min(item.min[1]);
        max[0] = max[0].max(item.max[0]);
        max[1] = max[1].max(item.max[1]);
    }
    if slice.len() <= LEAF_CAPACITY {
        let offset = out.len() as u32;
        out.extend_from_slice(slice);
        nodes.push(EdgeNode {
            min,
            max,
            offset,
            count: slice.len() as u32,
        });
        return;
    }
    let axis = usize::from((max[1] - min[1]) > (max[0] - min[0]));
    let mid = slice.len() / 2;
    slice.select_nth_unstable_by(mid, |a, b| {
        let ca = a.min[axis] + a.max[axis];
        let cb = b.min[axis] + b.max[axis];
        ca.total_cmp(&cb)
    });
    let idx = nodes.len();
    nodes.push(EdgeNode {
        min,
        max,
        offset: 0,
        count: 0,
    });
    let (left, right) = slice.split_at_mut(mid);
    build_bvh(nodes, out, left);
    nodes[idx].offset = nodes.len() as u32;
    build_bvh(nodes, out, right);
}

#[inline]
fn box_dist_sq(node: &EdgeNode, point: [f64; 2]) -> f64 {
    let dx = (node.min[0] - point[0])
        .max(point[0] - node.max[0])
        .max(0.0);
    let dy = (node.min[1] - point[1])
        .max(point[1] - node.max[1])
        .max(0.0);
    dx * dx + dy * dy
}
