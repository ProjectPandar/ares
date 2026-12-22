//! Geometry intersection for `ExclusionVolumePathCheck.cpp:148-176`.

use super::PreparedRegion;
use crate::geometry::{BoundingBox, Line, Point};

const Z_EPSILON_MM: f64 = 1e-6;
const SCALED_EPSILON: i64 = 100;

fn scaled_point(point: [f64; 3]) -> Point {
    Point::new(
        (point[0] / 1e-6).round() as i64,
        (point[1] / 1e-6).round() as i64,
    )
}

fn line_bbox(a: Point, b: Point) -> BoundingBox {
    BoundingBox::new(
        Point::new(
            a.x().min(b.x()) - SCALED_EPSILON,
            a.y().min(b.y()) - SCALED_EPSILON,
        ),
        Point::new(
            a.x().max(b.x()) + SCALED_EPSILON,
            a.y().max(b.y()) + SCALED_EPSILON,
        ),
    )
}

fn intervals_overlap(mut a_min: i128, mut a_max: i128, mut b_min: i128, mut b_max: i128) -> bool {
    if a_min > a_max {
        std::mem::swap(&mut a_min, &mut a_max);
    }
    if b_min > b_max {
        std::mem::swap(&mut b_min, &mut b_max);
    }
    a_min.max(b_min) <= a_max.min(b_max)
}

fn collinear_segments_overlap(a: (Point, Point), b: (Point, Point)) -> bool {
    let dir_x = i128::from(a.1.x() - a.0.x());
    let dir_y = i128::from(a.1.y() - a.0.y());
    if dir_x == 0 && dir_y == 0 {
        return a.0 == b.0 || a.0 == b.1;
    }
    let cross = |bx: Point, by: Point| {
        dir_x * i128::from(by.y() - a.0.y()) - dir_y * i128::from(bx.x() - a.0.x())
    };
    if cross(b.0, b.0) != 0 || cross(b.1, b.1) != 0 {
        return false;
    }
    if dir_x.abs() >= dir_y.abs() {
        intervals_overlap(
            i128::from(a.0.x()),
            i128::from(a.1.x()),
            i128::from(b.0.x()),
            i128::from(b.1.x()),
        )
    } else {
        intervals_overlap(
            i128::from(a.0.y()),
            i128::from(a.1.y()),
            i128::from(b.0.y()),
            i128::from(b.1.y()),
        )
    }
}

fn overlaps_collinear_boundary(a: Point, b: Point, edges: &[(Point, Point)]) -> bool {
    let bounds = line_bbox(a, b);
    edges.iter().any(|&(edge_a, edge_b)| {
        bounds.overlap(line_bbox(edge_a, edge_b))
            && collinear_segments_overlap((a, b), (edge_a, edge_b))
    })
}

fn segments_intersect(a1: Point, b1: Point, a2: Point, b2: Point) -> bool {
    Line::new(a1, b1).intersection(Line::new(a2, b2)).is_some()
}

fn clip_segment_to_z_range(
    from: [f64; 3],
    to: [f64; 3],
    z_min: f64,
    z_max: f64,
) -> Option<([f64; 3], [f64; 3])> {
    let segment_min_z = from[2].min(to[2]);
    let segment_max_z = from[2].max(to[2]);
    if segment_max_z < z_min - Z_EPSILON_MM || segment_min_z > z_max + Z_EPSILON_MM {
        return None;
    }
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let dz = to[2] - from[2];
    if dz.abs() < Z_EPSILON_MM {
        if from[2] < z_min - Z_EPSILON_MM || from[2] > z_max + Z_EPSILON_MM {
            return None;
        }
    } else {
        let z0 = (z_min - from[2]) / dz;
        let z1 = (z_max - from[2]) / dz;
        t0 = t0.max(z0.min(z1));
        t1 = t1.min(z0.max(z1));
        if t0 > t1 + Z_EPSILON_MM {
            return None;
        }
    }
    t0 = t0.clamp(0.0, 1.0);
    t1 = t1.clamp(0.0, 1.0);
    let clipped = |t: f64| {
        [
            from[0] + t * (to[0] - from[0]),
            from[1] + t * (to[1] - from[1]),
            from[2] + t * (to[2] - from[2]),
        ]
    };
    Some((clipped(t0), clipped(t1)))
}

pub(super) fn segment_intersects_region(
    from: [f64; 3],
    to: [f64; 3],
    z_known: bool,
    region: &PreparedRegion,
) -> bool {
    let (clipped_from, clipped_to) = if z_known {
        let Some(clipped) =
            clip_segment_to_z_range(from, to, region.region.z_min, region.region.z_max)
        else {
            return false;
        };
        clipped
    } else {
        (from, to)
    };
    let a = scaled_point(clipped_from);
    let b = scaled_point(clipped_to);
    if !line_bbox(a, b).overlap(region.bbox) {
        return false;
    }
    if region.region.polygon.contains(&a) || region.region.polygon.contains(&b) {
        return true;
    }
    if a == b {
        return false;
    }
    if region
        .edges
        .iter()
        .any(|&(edge_a, edge_b)| segments_intersect(a, b, edge_a, edge_b))
    {
        return true;
    }
    overlaps_collinear_boundary(a, b, &region.edges)
}
