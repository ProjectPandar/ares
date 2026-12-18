//! BVH, Y-slab index construction, and exact-integer distance helpers for
//! `ExPolyContainmentIndex`.

use crate::geometry::{Point, Polygon};

const LEAF_SIZE: usize = 8;
pub(super) const MARGIN: i64 = 9;
pub(super) const STRICT_DIST_SQ: f64 = 65.0;

#[derive(Clone, Copy)]
pub(super) struct IntSeg {
    pub(super) ax: i64,
    pub(super) ay: i64,
    pub(super) bx: i64,
    pub(super) by: i64,
    pub(super) min_x: i64,
    pub(super) min_y: i64,
    pub(super) max_x: i64,
    pub(super) max_y: i64,
}

impl IntSeg {
    #[inline]
    pub(super) fn new(a: Point, b: Point) -> Self {
        let (ax, ay, bx, by) = (a.x(), a.y(), b.x(), b.y());
        Self {
            ax,
            ay,
            bx,
            by,
            min_x: ax.min(bx),
            min_y: ay.min(by),
            max_x: ax.max(bx),
            max_y: ay.max(by),
        }
    }

    #[inline]
    pub(super) fn bounds(&self) -> [i64; 4] {
        [self.min_x, self.min_y, self.max_x, self.max_y]
    }
}

#[derive(Clone, Copy)]
pub(super) struct IntBvhNode {
    pub(super) bounds: [i64; 4],
    pub(super) offset: u32,
    pub(super) count: u32,
}

pub(super) fn push_poly_edges(poly: &Polygon, out: &mut Vec<IntSeg>) {
    let pts = poly.points();
    if pts.len() < 2 {
        return;
    }
    for pair in pts.windows(2) {
        out.push(IntSeg::new(pair[0], pair[1]));
    }
    out.push(IntSeg::new(pts[pts.len() - 1], pts[0]));
}

pub(super) fn build_bvh(nodes: &mut Vec<IntBvhNode>, out: &mut Vec<IntSeg>, slice: &mut [IntSeg]) {
    let bounds = slice[1..].iter().fold(slice[0].bounds(), |acc, s| {
        [
            acc[0].min(s.min_x),
            acc[1].min(s.min_y),
            acc[2].max(s.max_x),
            acc[3].max(s.max_y),
        ]
    });
    if slice.len() <= LEAF_SIZE {
        let offset = out.len() as u32;
        out.extend_from_slice(slice);
        nodes.push(IntBvhNode {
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
        ca.cmp(&cb)
    });
    let idx = nodes.len();
    nodes.push(IntBvhNode {
        bounds,
        offset: 0,
        count: 0,
    });
    let (left, right) = slice.split_at_mut(mid);
    build_bvh(nodes, out, left);
    nodes[idx].offset = nodes.len() as u32;
    build_bvh(nodes, out, right);
}

pub(super) fn build_y_slabs(edges: &[IntSeg]) -> (i64, i64, usize, Vec<u32>, Vec<u32>) {
    if edges.is_empty() {
        return (0, 1, 0, Vec::new(), Vec::new());
    }
    let mut min_y = edges[0].min_y;
    let mut max_y = edges[0].max_y;
    for e in &edges[1..] {
        min_y = min_y.min(e.min_y);
        max_y = max_y.max(e.max_y);
    }
    let slab_min = min_y - 16;
    let span = (max_y + 16 - slab_min).max(32);
    let count = (edges.len() / 4).clamp(4, 64);
    let height = ((span + count as i64 - 1) / count as i64).max(16);
    let mut counts = vec![0_u32; count];
    for e in edges {
        let s0 = (((e.min_y - MARGIN - slab_min) / height).clamp(0, count as i64 - 1)) as usize;
        let s1 = (((e.max_y + MARGIN - slab_min) / height).clamp(0, count as i64 - 1)) as usize;
        for c in &mut counts[s0..=s1] {
            *c += 1;
        }
    }
    let mut offsets = vec![0_u32; count + 1];
    for i in 0..count {
        offsets[i + 1] = offsets[i] + counts[i];
    }
    let mut cursors = offsets[..count].to_vec();
    let mut indices = vec![0_u32; offsets[count] as usize];
    for (idx, e) in edges.iter().enumerate() {
        let s0 = (((e.min_y - MARGIN - slab_min) / height).clamp(0, count as i64 - 1)) as usize;
        let s1 = (((e.max_y + MARGIN - slab_min) / height).clamp(0, count as i64 - 1)) as usize;
        for cursor in &mut cursors[s0..=s1] {
            indices[*cursor as usize] = idx as u32;
            *cursor += 1;
        }
    }
    (slab_min, height, count, offsets, indices)
}

#[inline(always)]
pub(super) fn dist_sq_pts(a: Point, b: Point) -> f64 {
    let dx = (b.x() - a.x()) as f64;
    let dy = (b.y() - a.y()) as f64;
    dx * dx + dy * dy
}

#[inline(always)]
pub(super) fn point_seg_dist_sq(px: i64, py: i64, e: &IntSeg) -> f64 {
    point_raw_seg_dist_sq((px, py), (e.ax, e.ay), (e.bx, e.by))
}

#[inline(always)]
fn point_raw_seg_dist_sq((px, py): (i64, i64), (ax, ay): (i64, i64), (bx, by): (i64, i64)) -> f64 {
    let vx = (bx - ax) as f64;
    let vy = (by - ay) as f64;
    let wx = (px - ax) as f64;
    let wy = (py - ay) as f64;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 0.0 {
        return wx * wx + wy * wy;
    }
    let t = (wx * vx + wy * vy) / len_sq;
    if t <= 0.0 {
        wx * wx + wy * wy
    } else if t >= 1.0 {
        let ux = (px - bx) as f64;
        let uy = (py - by) as f64;
        ux * ux + uy * uy
    } else {
        let dx = wx - t * vx;
        let dy = wy - t * vy;
        dx * dx + dy * dy
    }
}

#[inline]
pub(super) fn segments_within_sq(a: Point, b: Point, e: &IntSeg) -> bool {
    let (ax, ay, bx, by) = (a.x(), a.y(), b.x(), b.y());
    if ax.max(bx) + MARGIN < e.min_x
        || ax.min(bx) - MARGIN > e.max_x
        || ay.max(by) + MARGIN < e.min_y
        || ay.min(by) - MARGIN > e.max_y
    {
        return false;
    }
    let orient = |px: i64, py: i64, qx: i64, qy: i64, rx: i64, ry: i64| -> i128 {
        (qx - px) as i128 * (ry - py) as i128 - (qy - py) as i128 * (rx - px) as i128
    };
    let o1 = orient(ax, ay, bx, by, e.ax, e.ay);
    let o2 = orient(ax, ay, bx, by, e.bx, e.by);
    let o3 = orient(e.ax, e.ay, e.bx, e.by, ax, ay);
    let o4 = orient(e.ax, e.ay, e.bx, e.by, bx, by);
    if (o1 == 0 || o2 == 0 || (o1 > 0) != (o2 > 0)) && (o3 == 0 || o4 == 0 || (o3 > 0) != (o4 > 0))
    {
        return true;
    }
    point_raw_seg_dist_sq((ax, ay), (e.ax, e.ay), (e.bx, e.by)) <= STRICT_DIST_SQ
        || point_raw_seg_dist_sq((bx, by), (e.ax, e.ay), (e.bx, e.by)) <= STRICT_DIST_SQ
        || point_raw_seg_dist_sq((e.ax, e.ay), (ax, ay), (bx, by)) <= STRICT_DIST_SQ
        || point_raw_seg_dist_sq((e.bx, e.by), (ax, ay), (bx, by)) <= STRICT_DIST_SQ
}
