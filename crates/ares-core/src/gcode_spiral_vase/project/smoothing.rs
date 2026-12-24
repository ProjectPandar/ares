use super::{Movement, format_axis, format_e, set_word, word_value};
use crate::{
    Point2,
    gcode_spiral_vase::{
        distance_f32, geometry::project_point_to_segment, nearest_point_on_polyline,
    },
};

#[derive(Clone, Copy)]
struct SegmentEntry {
    start: [f32; 2],
    end: [f32; 2],
    orig_index: u32,
    bounds: [f32; 4],
}

#[derive(Clone, Copy)]
struct Node {
    bounds: [f32; 4],
    offset: u32,
    count: u32,
}

pub(super) struct PreviousLayerIndex {
    nodes: Vec<Node>,
    segments: Vec<SegmentEntry>,
}

struct BestHit {
    dist: f32,
    idx: u32,
    proj: [f32; 2],
}

impl BestHit {
    #[inline]
    fn consider(&mut self, seg: &SegmentEntry, point: [f32; 2]) {
        let proj = project_point_to_segment(seg.start, seg.end, point);
        let dist = distance_f32(proj, point);
        if dist
            .total_cmp(&self.dist)
            .then_with(|| seg.orig_index.cmp(&self.idx))
            .is_lt()
        {
            self.dist = dist;
            self.idx = seg.orig_index;
            self.proj = proj;
        }
    }
}

impl PreviousLayerIndex {
    pub(super) fn new(previous_layer: &[Point2]) -> Self {
        if previous_layer.len() < 2 {
            return Self {
                nodes: Vec::new(),
                segments: Vec::new(),
            };
        }
        let mut raw = Vec::with_capacity(previous_layer.len() - 1);
        let mut prev = [previous_layer[0].x() as f32, previous_layer[0].y() as f32];
        for (idx, pt) in previous_layer[1..].iter().enumerate() {
            let next = [pt.x() as f32, pt.y() as f32];
            raw.push(SegmentEntry {
                start: prev,
                end: next,
                orig_index: idx as u32,
                bounds: [
                    prev[0].min(next[0]),
                    prev[1].min(next[1]),
                    prev[0].max(next[0]),
                    prev[1].max(next[1]),
                ],
            });
            prev = next;
        }
        let mut nodes = Vec::with_capacity(raw.len());
        let mut segments = Vec::with_capacity(raw.len());
        build_bvh(&mut nodes, &mut segments, &mut raw);
        Self { nodes, segments }
    }

    fn nearest(&self, point: [f32; 2]) -> Option<[f32; 2]> {
        if self.nodes.is_empty() {
            return nearest_point_on_polyline(&[], point);
        }
        let mut best = BestHit {
            dist: f32::INFINITY,
            idx: u32::MAX,
            proj: [0.0_f32; 2],
        };
        self.query_bvh(0, point, &mut best);
        (best.idx != u32::MAX).then_some(best.proj)
    }

    fn query_bvh(&self, node_idx: usize, point: [f32; 2], best: &mut BestHit) {
        let node = self.nodes[node_idx];
        if node.count > 0 {
            let start = node.offset as usize;
            for seg in &self.segments[start..start + node.count as usize] {
                best.consider(seg, point);
            }
            return;
        }
        let left = node_idx + 1;
        let right = node.offset as usize;
        let dl = box_lower_dist(self.nodes[left].bounds, point);
        let dr = box_lower_dist(self.nodes[right].bounds, point);
        let (first, d_first, second, d_second) = if dl <= dr {
            (left, dl, right, dr)
        } else {
            (right, dr, left, dl)
        };
        if can_reach(d_first, best.dist) {
            self.query_bvh(first, point, best);
        }
        if can_reach(d_second, best.dist) {
            self.query_bvh(second, point, best);
        }
    }
}

fn union_bounds(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn build_bvh(nodes: &mut Vec<Node>, out: &mut Vec<SegmentEntry>, slice: &mut [SegmentEntry]) {
    let bounds = slice[1..]
        .iter()
        .fold(slice[0].bounds, |acc, s| union_bounds(acc, s.bounds));
    if slice.len() <= 4 {
        slice.sort_unstable_by_key(|s| s.orig_index);
        let offset = out.len() as u32;
        out.extend_from_slice(slice);
        nodes.push(Node {
            bounds,
            offset,
            count: slice.len() as u32,
        });
        return;
    }
    let axis = usize::from((bounds[3] - bounds[1]) > (bounds[2] - bounds[0]));
    let mid = slice.len() / 2;
    slice.select_nth_unstable_by(mid, |a, b| {
        let ca = a.start[axis] + a.end[axis];
        let cb = b.start[axis] + b.end[axis];
        ca.total_cmp(&cb)
            .then_with(|| a.orig_index.cmp(&b.orig_index))
    });
    let idx = nodes.len();
    nodes.push(Node {
        bounds,
        offset: 0,
        count: 0,
    });
    let (left, right) = slice.split_at_mut(mid);
    build_bvh(nodes, out, left);
    nodes[idx].offset = nodes.len() as u32;
    build_bvh(nodes, out, right);
}

#[inline]
fn box_lower_dist(bounds: [f32; 4], point: [f32; 2]) -> f32 {
    let dx = (bounds[0] - point[0]).max(point[0] - bounds[2]).max(0.0);
    let dy = (bounds[1] - point[1]).max(point[1] - bounds[3]).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn can_reach(lower: f32, best: f32) -> bool {
    !best.is_finite() || lower <= best * (1.0 + 4.0 * f32::EPSILON) + 1e-6
}

pub(super) struct SmoothRequest<'a> {
    pub(super) normal: String,
    pub(super) movement: Movement,
    pub(super) progress: f64,
    pub(super) previous_layer: &'a PreviousLayerIndex,
    pub(super) maximum_distance: f32,
    pub(super) minimum_segment_length: f32,
    pub(super) xyz_digits: usize,
    pub(super) e_digits: usize,
}

pub(super) fn smooth_line(
    request: SmoothRequest<'_>,
    last_emitted: &mut Option<Point2>,
    current_layer: &mut Vec<Point2>,
) -> Option<String> {
    let SmoothRequest {
        mut normal,
        movement,
        progress,
        previous_layer,
        maximum_distance,
        minimum_segment_length,
        xyz_digits,
        e_digits,
    } = request;
    let original = Point2::new(movement.target_x, movement.target_y);
    current_layer.push(original);
    // Upstream `SpiralVaseHelpers` computes the projection, distance gate,
    // and interpolation entirely in float before the X/Y words format.
    let original_f = [movement.target_x as f32, movement.target_y as f32];
    let Some(nearest) = previous_layer.nearest(original_f) else {
        *last_emitted = Some(original);
        return Some(normal);
    };
    if distance_f32(nearest, original_f) >= maximum_distance {
        *last_emitted = Some(original);
        return Some(normal);
    }
    let factor = progress as f32;
    let target_f = [
        nearest[0] * (1.0 - factor) + original_f[0] * factor,
        nearest[1] * (1.0 - factor) + original_f[1] * factor,
    ];
    let target = Point2::new(f64::from(target_f[0]), f64::from(target_f[1]));
    let last = last_emitted.unwrap_or(original);
    let adjusted_length = distance_f32([last.x() as f32, last.y() as f32], target_f);
    if adjusted_length < minimum_segment_length {
        return None;
    }
    normal = set_word(&normal, 'X', format_axis(target.x(), xyz_digits));
    normal = set_word(&normal, 'Y', format_axis(target.y(), xyz_digits));
    if let Some(e) = word_value(&normal, 'E') {
        let scaled = e as f32 * adjusted_length / movement.xy_distance as f32;
        normal = set_word(&normal, 'E', format_e(f64::from(scaled), e_digits));
    }
    *last_emitted = Some(target);
    Some(normal)
}
