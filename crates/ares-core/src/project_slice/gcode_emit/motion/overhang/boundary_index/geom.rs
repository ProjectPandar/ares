//! Geometric primitives for `LowerBoundaryIndex` nearest, ray-crossing,
//! intersection, and segment-corridor clearance queries.

use super::MmSeg;

#[inline]
pub(super) fn boxes_overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

#[inline]
pub(super) fn box_dist_sq(bounds: [f64; 4], origin: [f64; 2]) -> f64 {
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
pub(super) fn can_improve(lower_sq: f64, best_sq: f64) -> bool {
    !best_sq.is_finite() || lower_sq <= best_sq * (1.0 + 4.0 * f64::EPSILON)
}

#[inline]
pub(super) fn segment_distance_sq_mm(seg: &MmSeg, origin: [f64; 2]) -> f64 {
    point_segment_dist_sq(origin, [seg.ax, seg.ay], [seg.bx, seg.by])
}

#[inline]
pub(super) fn point_segment_dist_sq(origin: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let vx = b[0] - a[0];
    let vy = b[1] - a[1];
    let vax = origin[0] - a[0];
    let vay = origin[1] - a[1];
    let length_squared = vx * vx + vy * vy;
    if length_squared == 0.0 {
        return vax * vax + vay * vay;
    }
    let t = (vax * vx + vay * vy) / length_squared;
    if t <= 0.0 {
        vax * vax + vay * vay
    } else if t >= 1.0 {
        let vbx = origin[0] - b[0];
        let vby = origin[1] - b[1];
        vbx * vbx + vby * vby
    } else {
        let dx = t * vx - vax;
        let dy = t * vy - vay;
        dx * dx + dy * dy
    }
}

#[inline]
pub(super) fn box_outside_corridor(
    bounds: [f64; 4],
    a: [f64; 2],
    normal: [f64; 2],
    sep_limit_sq: f64,
) -> bool {
    if normal[0] == 0.0 && normal[1] == 0.0 {
        return false;
    }
    let px0 = (bounds[0] - a[0]) * normal[0];
    let px1 = (bounds[2] - a[0]) * normal[0];
    let py0 = (bounds[1] - a[1]) * normal[1];
    let py1 = (bounds[3] - a[1]) * normal[1];
    let p_min = px0.min(px1) + py0.min(py1);
    if p_min > 0.0 && p_min * p_min > sep_limit_sq {
        return true;
    }
    let p_max = px0.max(px1) + py0.max(py1);
    p_max < 0.0 && p_max * p_max > sep_limit_sq
}

#[inline]
pub(super) fn seg_seg_within_sq(a: [f64; 2], b: [f64; 2], seg: &MmSeg, limit_sq: f64) -> bool {
    let c = [seg.ax, seg.ay];
    let d = [seg.bx, seg.by];
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let ab = [b[0] - a[0], b[1] - a[1]];
    let cd = [d[0] - c[0], d[1] - c[1]];
    let d1 = cross(ab, [c[0] - a[0], c[1] - a[1]]);
    let d2 = cross(ab, [d[0] - a[0], d[1] - a[1]]);
    let d3 = cross(cd, [a[0] - c[0], a[1] - c[1]]);
    let d4 = cross(cd, [b[0] - c[0], b[1] - c[1]]);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    point_segment_dist_sq(a, c, d) <= limit_sq
        || point_segment_dist_sq(b, c, d) <= limit_sq
        || point_segment_dist_sq(c, a, b) <= limit_sq
        || point_segment_dist_sq(d, a, b) <= limit_sq
}

#[inline]
pub(super) fn append_hit(line: [[f64; 2]; 2], seg: &MmSeg, hits: &mut Vec<(f64, [f64; 2], u32)>) {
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
