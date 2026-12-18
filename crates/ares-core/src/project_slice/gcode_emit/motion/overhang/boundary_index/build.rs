use super::{BvhNode, LEAF_SIZE, MmSeg, union_bounds};
use crate::geometry::Polygon;

pub(super) fn push_polygon_segments(polygon: &Polygon, scale_factor: f64, out: &mut Vec<MmSeg>) {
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

pub(super) fn build_bvh(nodes: &mut Vec<BvhNode>, out: &mut Vec<MmSeg>, slice: &mut [MmSeg]) {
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
