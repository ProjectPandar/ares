//! Dimension dispatch and the finite facet set of the Delaunay search space.
use super::delaunay2;
use super::delaunay3;
use super::predicates;

pub(super) struct Delaunay {
    pub faces: Vec<[u32; 3]>,
    pub cells: usize,
}

fn equal(a: [f64; 3], b: [f64; 3]) -> bool {
    a == b
}

fn axes(p: [f64; 3], q: [f64; 3], r: [f64; 3]) -> Option<(usize, usize)> {
    let pairs = [(0, 1), (1, 2), (0, 2)];
    for (i, j) in pairs {
        let o = predicates::orient2d([p[i], p[j]], [q[i], q[j]], [r[i], r[j]]);
        if o != 0 {
            return Some((i, j));
        }
    }
    None
}

/// None when the affine dimension is below 2 (CGAL returns NOT_VALID).
pub(super) fn build(points: &[[f64; 3]]) -> Option<Delaunay> {
    let mut p1 = None;
    let p0 = points[0];
    for (i, &p) in points.iter().enumerate().skip(1) {
        if !equal(p, p0) {
            p1 = Some(i);
            break;
        }
    }
    let p1_idx = p1?;
    let q0 = points[p1_idx];
    let mut p2 = None;
    for (i, &p) in points.iter().enumerate() {
        if i != 0 && i != p1_idx && !predicates::collinear(p0, q0, p) {
            p2 = Some(i);
            break;
        }
    }
    let p2_idx = p2?;
    let r0 = points[p2_idx];
    let dim3 = points
        .iter()
        .any(|&p| predicates::orientation(p0, q0, r0, p) != 0);
    if dim3 {
        let (faces, cells) = delaunay3::triangulate(points);
        Some(Delaunay { faces, cells })
    } else {
        let (i, j) = axes(p0, q0, r0).expect("non-collinear points have a projection");
        let (faces, cells) = delaunay2::triangulate(points, (i, j));
        Some(Delaunay { faces, cells })
    }
}
