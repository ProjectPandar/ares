//! Pre-unscaled lower-layer boundary spatial index for `overhang::estimate`.
//! Preserves exact `LinesDistancer<Linef>` f64 endpoint semantics (`nearest_mm`,
//! `outside_mm`, and `intersections_sorted_mm`) while avoiding per-visit rebuilds
//! and 2D X-split branching on 1D ray-crossing classification.

mod build;
mod geom;
mod slab;

use build::{build_bvh, push_polygon_segments};
use geom::{
    append_hit, box_dist_sq, box_outside_corridor, boxes_overlap, can_improve, seg_seg_within_sq,
    segment_distance_sq_mm,
};
use slab::SlabIndex;

use crate::geometry::ExPolygon;

const LEAF_SIZE: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct MmSeg {
    pub(super) ax: f64,
    pub(super) ay: f64,
    pub(super) bx: f64,
    pub(super) by: f64,
    pub(super) orig_index: u32,
}

impl MmSeg {
    #[inline]
    fn bounds(&self) -> [f64; 4] {
        [
            self.ax.min(self.bx),
            self.ay.min(self.by),
            self.ax.max(self.bx),
            self.ay.max(self.by),
        ]
    }
}

#[derive(Clone, Copy)]
struct BvhNode {
    bounds: [f64; 4],
    offset: u32,
    count: u32,
}

pub(in crate::project_slice::gcode_emit) struct LowerBoundaryIndex {
    nodes: Vec<BvhNode>,
    segments: Vec<MmSeg>,
    y_slabs: SlabIndex,
    x_slabs: SlabIndex,
}

impl LowerBoundaryIndex {
    pub(in crate::project_slice::gcode_emit) fn empty() -> Self {
        Self {
            nodes: Vec::new(),
            segments: Vec::new(),
            y_slabs: SlabIndex::empty(),
            x_slabs: SlabIndex::empty(),
        }
    }

    #[inline]
    pub(in crate::project_slice::gcode_emit) fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    pub(in crate::project_slice::gcode_emit) fn from_slices(
        slices: &[ExPolygon],
        scale_factor: f64,
    ) -> Self {
        let mut raw = Vec::new();
        for expoly in slices {
            push_polygon_segments(expoly.contour(), scale_factor, &mut raw);
            for hole in expoly.holes() {
                push_polygon_segments(hole, scale_factor, &mut raw);
            }
        }
        if raw.is_empty() {
            return Self::empty();
        }
        let mut nodes = Vec::with_capacity((raw.len() / 2).max(1));
        let mut segments = Vec::with_capacity(raw.len());
        build_bvh(&mut nodes, &mut segments, &mut raw);
        let y_slabs = SlabIndex::build(&segments, 1);
        let x_slabs = SlabIndex::build(&segments, 0);
        Self {
            nodes,
            segments,
            y_slabs,
            x_slabs,
        }
    }

    #[inline]
    pub(super) fn nearest_squared_mm_hinted(
        &self,
        origin: [f64; 2],
        hint_seg: &mut u32,
    ) -> Option<f64> {
        if self.nodes.is_empty() {
            return None;
        }
        let hint_idx = (*hint_seg as usize).min(self.segments.len() - 1);
        let mut best = segment_distance_sq_mm(&self.segments[hint_idx], origin);
        let mut best_seg = hint_idx as u32;
        self.visit_nearest(0, origin, &mut best, &mut best_seg);
        *hint_seg = best_seg;
        best.is_finite().then_some(best)
    }

    fn visit_nearest(&self, node_idx: usize, origin: [f64; 2], best: &mut f64, best_seg: &mut u32) {
        let node = self.nodes[node_idx];
        if node.count > 0 {
            self.visit_nearest_leaf(node, origin, best, best_seg);
            return;
        }
        let left = node_idx + 1;
        let right = node.offset as usize;
        let dl = box_dist_sq(self.nodes[left].bounds, origin);
        let dr = box_dist_sq(self.nodes[right].bounds, origin);
        let (first, d_first, second, d_second) = if dl < dr {
            (left, dl, right, dr)
        } else {
            (right, dr, left, dl)
        };
        if can_improve(d_first, *best) {
            self.visit_nearest(first, origin, best, best_seg);
        }
        if can_improve(d_second, *best) {
            self.visit_nearest(second, origin, best, best_seg);
        }
    }

    #[inline]
    fn visit_nearest_leaf(
        &self,
        node: BvhNode,
        origin: [f64; 2],
        best: &mut f64,
        best_seg: &mut u32,
    ) {
        let start = node.offset as usize;
        for (rel, seg) in self.segments[start..start + node.count as usize]
            .iter()
            .enumerate()
        {
            let d = segment_distance_sq_mm(seg, origin);
            if d < *best {
                *best = d;
                *best_seg = (start + rel) as u32;
            }
        }
    }

    #[inline]
    pub(super) fn outside_mm(&self, point: [f64; 2]) -> i32 {
        if self.segments.is_empty() {
            return 1;
        }
        let x_counts = self.ray_counts_mm(point, 0);
        classify_counts(x_counts)
            .unwrap_or_else(|| classify_counts(self.ray_counts_mm(point, 1)).unwrap_or(0))
    }

    fn ray_counts_mm(&self, point: [f64; 2], coordinate: usize) -> (i32, i32) {
        let bucket = if coordinate == 0 {
            self.y_slabs.bucket(point[1])
        } else {
            self.x_slabs.bucket(point[0])
        };
        let mut counts = (0_i32, 0_i32);
        for &seg_idx in bucket {
            let child = leaf_counts_mm(&self.segments[seg_idx as usize], point, coordinate);
            if child.0 < 0 || child.1 < 0 {
                return (-1, -1);
            }
            counts.0 += child.0;
            counts.1 += child.1;
        }
        counts
    }

    pub(super) fn intersections_sorted_mm(
        &self,
        line: [[f64; 2]; 2],
        hits: &mut Vec<(f64, [f64; 2], u32)>,
    ) {
        hits.clear();
        if self.nodes.is_empty() {
            let _ = crate::geometry::LineDistanceTree::new(&[]).intersections_sorted_mm(line, 1.0);
            return;
        }
        let q_bounds = [
            line[0][0].min(line[1][0]),
            line[0][1].min(line[1][1]),
            line[0][0].max(line[1][0]),
            line[0][1].max(line[1][1]),
        ];
        self.collect_intersections(0, line, q_bounds, hits);
        hits.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
    }

    fn collect_intersections(
        &self,
        node_idx: usize,
        line: [[f64; 2]; 2],
        q_bounds: [f64; 4],
        hits: &mut Vec<(f64, [f64; 2], u32)>,
    ) {
        let node = self.nodes[node_idx];
        if !boxes_overlap(node.bounds, q_bounds) {
            return;
        }
        if node.count > 0 {
            let start = node.offset as usize;
            for seg in &self.segments[start..start + node.count as usize] {
                append_hit(line, seg, hits);
            }
            return;
        }
        let left = node_idx + 1;
        let right = node.offset as usize;
        self.collect_intersections(left, line, q_bounds, hits);
        self.collect_intersections(right, line, q_bounds, hits);
    }

    /// Returns `true` if any boundary segment lies within squared distance `limit_sq`
    /// of segment `a -> b` (conservative: never returns `false` when within `limit_sq`).
    #[inline]
    pub(super) fn any_segment_within_sq(&self, a: [f64; 2], b: [f64; 2], limit_sq: f64) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let limit = limit_sq.sqrt() * (1.0 + 1e-9);
        let limit_sq_hi = limit * limit;
        let q_bounds = [
            a[0].min(b[0]) - limit,
            a[1].min(b[1]) - limit,
            a[0].max(b[0]) + limit,
            a[1].max(b[1]) + limit,
        ];
        let normal = [-(b[1] - a[1]), b[0] - a[0]];
        let sep_limit_sq = limit_sq_hi * (normal[0] * normal[0] + normal[1] * normal[1]);
        let query = SegmentCorridorQuery {
            a,
            b,
            q_bounds,
            normal,
            sep_limit_sq,
            limit_sq_hi,
        };
        self.visit_segment_within(0, &query)
    }

    fn visit_segment_within(&self, node_idx: usize, query: &SegmentCorridorQuery) -> bool {
        let node = self.nodes[node_idx];
        if !boxes_overlap(node.bounds, query.q_bounds)
            || box_outside_corridor(node.bounds, query.a, query.normal, query.sep_limit_sq)
        {
            return false;
        }
        if node.count > 0 {
            let start = node.offset as usize;
            return self.segments[start..start + node.count as usize]
                .iter()
                .any(|seg| seg_seg_within_sq(query.a, query.b, seg, query.limit_sq_hi));
        }
        let left = node_idx + 1;
        let right = node.offset as usize;
        self.visit_segment_within(left, query) || self.visit_segment_within(right, query)
    }
}

struct SegmentCorridorQuery {
    a: [f64; 2],
    b: [f64; 2],
    q_bounds: [f64; 4],
    normal: [f64; 2],
    sep_limit_sq: f64,
    limit_sq_hi: f64,
}

#[inline]
fn union_bounds(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

#[inline]
fn classify_counts(counts: (i32, i32)) -> Option<i32> {
    if counts.0 < 0 || counts.1 < 0 {
        Some(0)
    } else if counts.0 % 2 == 1 && counts.1 % 2 == 1 {
        Some(-1)
    } else if counts.0 % 2 == 0 && counts.1 % 2 == 0 {
        Some(1)
    } else {
        None
    }
}

#[inline]
fn leaf_counts_mm(seg: &MmSeg, point: [f64; 2], coordinate: usize) -> (i32, i32) {
    let (a_coord, b_coord, a_other, b_other) = if coordinate == 0 {
        (seg.ax, seg.bx, seg.ay, seg.by)
    } else {
        (seg.ay, seg.by, seg.ax, seg.bx)
    };
    let point_other = point[1 - coordinate];
    if point_other < a_other.min(b_other) || point_other >= a_other.max(b_other) {
        return (0, 0);
    }
    let point_coord = point[coordinate];
    let line_max = a_coord.max(b_coord);
    let line_min = a_coord.min(b_coord);
    if point_coord > line_max {
        return (1, 0);
    }
    if point_coord < line_min {
        return (0, 1);
    }
    let t = (point_other - a_other) / (b_other - a_other);
    let intersection = a_coord + t * (b_coord - a_coord);
    if point_coord > intersection {
        (1, 0)
    } else if point_coord < intersection {
        (0, 1)
    } else {
        (-1, -1)
    }
}
