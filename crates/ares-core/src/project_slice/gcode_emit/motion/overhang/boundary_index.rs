//! Pre-unscaled lower-layer boundary spatial index for `overhang::estimate`.
//! Preserves exact `LinesDistancer<Linef>` f64 endpoint semantics (`nearest_mm`,
//! `outside_mm`, and `intersections_sorted_mm`) while avoiding per-visit rebuilds
//! and 2D X-split branching on 1D ray-crossing classification.

mod slab;

use slab::SlabIndex;

use crate::geometry::{ExPolygon, Polygon};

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
    pub(super) fn nearest_squared_mm(&self, origin: [f64; 2]) -> Option<f64> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best = f64::INFINITY;
        self.visit_nearest(0, origin, &mut best);
        best.is_finite().then_some(best)
    }

    fn visit_nearest(&self, node_idx: usize, origin: [f64; 2], best: &mut f64) {
        let node = self.nodes[node_idx];
        if node.count > 0 {
            let start = node.offset as usize;
            for seg in &self.segments[start..start + node.count as usize] {
                *best = (*best).min(segment_distance_sq_mm(seg, origin));
            }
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
            self.visit_nearest(first, origin, best);
        }
        if can_improve(d_second, *best) {
            self.visit_nearest(second, origin, best);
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

    pub(super) fn intersections_sorted_mm(&self, line: [[f64; 2]; 2]) -> Vec<[f64; 2]> {
        if self.nodes.is_empty() {
            return crate::geometry::LineDistanceTree::new(&[])
                .intersections_sorted_mm(line, 1.0)
                .into_iter()
                .map(|(pt, _)| pt)
                .collect();
        }
        let q_bounds = [
            line[0][0].min(line[1][0]),
            line[0][1].min(line[1][1]),
            line[0][0].max(line[1][0]),
            line[0][1].max(line[1][1]),
        ];
        let mut hits = Vec::new();
        self.collect_intersections(0, line, q_bounds, &mut hits);
        hits.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
        hits.into_iter().map(|hit| hit.1).collect()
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
}

fn push_polygon_segments(polygon: &Polygon, scale_factor: f64, out: &mut Vec<MmSeg>) {
    let pts = polygon.points();
    if pts.len() < 3 {
        return;
    }
    for pair in pts.windows(2) {
        let orig_index = out.len() as u32;
        out.push(MmSeg {
            ax: pair[0].x() as f64 * scale_factor,
            ay: pair[0].y() as f64 * scale_factor,
            bx: pair[1].x() as f64 * scale_factor,
            by: pair[1].y() as f64 * scale_factor,
            orig_index,
        });
    }
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let orig_index = out.len() as u32;
    out.push(MmSeg {
        ax: last.x() as f64 * scale_factor,
        ay: last.y() as f64 * scale_factor,
        bx: first.x() as f64 * scale_factor,
        by: first.y() as f64 * scale_factor,
        orig_index,
    });
}

fn build_bvh(nodes: &mut Vec<BvhNode>, out: &mut Vec<MmSeg>, slice: &mut [MmSeg]) {
    let bounds = slice[1..]
        .iter()
        .fold(slice[0].bounds(), |acc, s| union_bounds(acc, s.bounds()));
    if slice.len() <= LEAF_SIZE {
        let offset = out.len() as u32;
        out.extend_from_slice(slice);
        nodes.push(BvhNode {
            bounds,
            offset,
            count: slice.len() as u32,
        });
        return;
    }
    let use_y = (bounds[3] - bounds[1]) > (bounds[2] - bounds[0]);
    let mid = slice.len() / 2;
    slice.select_nth_unstable_by(mid, |a, b| {
        let ca = if use_y { a.ay + a.by } else { a.ax + a.bx };
        let cb = if use_y { b.ay + b.by } else { b.ax + b.bx };
        ca.total_cmp(&cb)
            .then_with(|| a.orig_index.cmp(&b.orig_index))
    });
    let idx = nodes.len();
    nodes.push(BvhNode {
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
fn union_bounds(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

#[inline]
fn boxes_overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

#[inline]
fn box_dist_sq(bounds: [f64; 4], origin: [f64; 2]) -> f64 {
    let dx = if bounds[0] > origin[0] {
        bounds[0] - origin[0]
    } else if bounds[2] < origin[0] {
        origin[0] - bounds[2]
    } else {
        0.0
    };
    let dy = if bounds[1] > origin[1] {
        bounds[1] - origin[1]
    } else if bounds[3] < origin[1] {
        origin[1] - bounds[3]
    } else {
        0.0
    };
    dx * dx + dy * dy
}

#[inline]
fn can_improve(lower_sq: f64, best_sq: f64) -> bool {
    !best_sq.is_finite() || lower_sq <= best_sq * (1.0 + 4.0 * f64::EPSILON)
}

#[inline]
fn segment_distance_sq_mm(seg: &MmSeg, origin: [f64; 2]) -> f64 {
    let vx = seg.bx - seg.ax;
    let vy = seg.by - seg.ay;
    let vax = origin[0] - seg.ax;
    let vay = origin[1] - seg.ay;
    let length_squared = vx * vx + vy * vy;
    if length_squared == 0.0 {
        return vax * vax + vay * vay;
    }
    let t = (vax * vx + vay * vy) / length_squared;
    if t <= 0.0 {
        vax * vax + vay * vay
    } else if t >= 1.0 {
        let vbx = origin[0] - seg.bx;
        let vby = origin[1] - seg.by;
        vbx * vbx + vby * vby
    } else {
        let dx = t * vx - vax;
        let dy = t * vy - vay;
        dx * dx + dy * dy
    }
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

#[inline]
fn append_hit(line: [[f64; 2]; 2], seg: &MmSeg, hits: &mut Vec<(f64, [f64; 2], u32)>) {
    if let Some(pt) = segment_intersection(line, [[seg.ax, seg.ay], [seg.bx, seg.by]]) {
        let dx = pt[0] - line[0][0];
        let dy = pt[1] - line[0][1];
        hits.push((dx * dx + dy * dy, pt, seg.orig_index));
    }
}

#[inline]
fn segment_intersection(first: [[f64; 2]; 2], second: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let v1 = [first[1][0] - first[0][0], first[1][1] - first[0][1]];
    let v2 = [second[1][0] - second[0][0], second[1][1] - second[0][1]];
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let denominator = cross(v1, v2);
    if denominator.abs() < 1e-4 {
        return None;
    }
    let v12 = [first[0][0] - second[0][0], first[0][1] - second[0][1]];
    let t1 = cross(v2, v12) / denominator;
    let t2 = cross(v1, v12) / denominator;
    if (0.0..=1.0).contains(&t1) && (0.0..=1.0).contains(&t2) {
        Some([first[0][0] + t1 * v1[0], first[0][1] + t1 * v1[1]])
    } else {
        None
    }
}
