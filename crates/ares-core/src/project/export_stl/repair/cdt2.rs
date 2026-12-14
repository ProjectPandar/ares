//! Single-loop CDT phase (CGAL 6.2, Triangulate_hole_polyline.h:1281-1547).

use std::collections::HashMap;

use super::self_intersection::exact::{exact_incircle_f64, exact_orient2d_f64};
use super::{Face, Vertex, cdt, cross, dot, minus, quad};

pub(super) fn hole_patch(vertices: &[Vertex], faces: &[Face], ring: &[usize]) -> Option<Vec<Face>> {
    let points: Vec<_> = ring.iter().map(|&v| vertices[v].map(f64::from)).collect();
    let existing = quad::existing_edges(faces, ring);
    let valid = |&[i, j, k]: &Face| quad::triangle_valid_sorted(&points, &existing, (i, j, k));
    let patch = projected_patch(&points)
        .filter(|patch| patch.iter().all(valid))
        .or_else(|| {
            // When only one quadrilateral diagonal is valid, every
            // subsequent successful search has the same two triangles.
            if ring.len() != 4 {
                return None;
            }
            let ac = [[0, 1, 2], [0, 2, 3]];
            let bd = [[0, 1, 3], [1, 2, 3]];
            match (ac.iter().all(valid), bd.iter().all(valid)) {
                (true, false) => Some(ac.to_vec()),
                (false, true) => Some(bd.to_vec()),
                _ => None,
            }
        })?;
    trace(ring, patch)
}

fn projected_patch(points: &[[f64; 3]]) -> Option<Vec<Face>> {
    let normal = average_normal(points)?;
    if !planar(points, &normal) {
        return None;
    }
    // Projection_traits_base_3.h:444-460. Positive rescaling to a
    // common unit length retains the lexicographic perturbation order.
    let [x, y, z] = normal;
    let u = normalized(if z.abs() >= y.abs() {
        [z, 0.0, -x]
    } else {
        [y, -x, 0.0]
    })?;
    let v = normalized(cross(normal, u))?;
    let projected: Vec<_> = points.iter().map(|&p| [dot(p, u), dot(p, v)]).collect();
    let ring = 0..points.len();
    let mut patch = cdt::triangulate(&projected, std::slice::from_ref(&ring))?;
    for face in &mut patch {
        face.sort_unstable();
    }
    Some(patch)
}

/// Tracer_polyhedron (Triangulate_hole_polygon_mesh.h:46-85) visits
/// left child, right child, then their parent. Store the vertices one
/// step before the closing-edge rotation performed by resolve_admitted.
fn trace(ring: &[usize], patch: Vec<Face>) -> Option<Vec<Face>> {
    let mut apex: HashMap<_, _> = patch.into_iter().map(|[i, j, k]| ((i, k), j)).collect();
    let last = ring.len() - 1;
    let mut stack = vec![(0, last, None)];
    let mut out = Vec::with_capacity(last - 1);
    while let Some((i, k, ready)) = stack.pop() {
        if let Some(j) = ready {
            let face = if i != 0 || k != last {
                [i, j, k]
            } else if k == 2 {
                [j, k, i]
            } else {
                [k, i, j]
            };
            out.push(face.map(|v| ring[v]));
        } else if i + 1 < k {
            let j = apex.remove(&(i, k))?;
            stack.extend([(i, k, Some(j)), (j, k, None), (i, j, None)]);
        }
    }
    apex.is_empty().then_some(out)
}

/// Fan average normal from the cycle start point: unnormalized
/// fan crosses, sign-flipped to the lexicographically positive
/// side, summed and divided by their count (CGAL `normal()`).
fn average_normal(points: &[[f64; 3]]) -> Option<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut count = 0usize;
    for i in 1..points.len() - 1 {
        let mut normal = cross(minus(points[i], points[0]), minus(points[i + 1], points[0]));
        if normal == [0.0; 3] {
            continue;
        }
        let flip = normal[0] < 0.0
            || (normal[0] == 0.0 && (normal[1] < 0.0 || (normal[1] == 0.0 && normal[2] < 0.0)));
        if flip {
            normal = normal.map(|value| -value);
        }
        for axis in 0..3 {
            sum[axis] += normal[axis];
        }
        count += 1;
    }
    if count == 0 || sum == [0.0; 3] {
        return None;
    }
    Some(sum.map(|value| value / count as f64))
}

/// `is_planar_2`: covariance minors over the points with the
/// first repeated at the end, and mean squared distance to the
/// centroid plane against `(bbox_diagonal/4)^2`.
fn planar(points: &[[f64; 3]], average: &[f64; 3]) -> bool {
    let count = points.len() as f64;
    let centroid = points.iter().fold([0.0; 3], |acc, p| {
        [
            acc[0] + p[0] / count,
            acc[1] + p[1] / count,
            acc[2] + p[2] / count,
        ]
    });
    let mut cov = [[0.0; 3]; 3];
    for p in points.iter().chain(std::iter::once(&points[0])) {
        let d = minus(*p, centroid);
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let minors = [
        cov[1][1] * cov[2][2] - cov[1][2] * cov[1][2],
        cov[0][0] * cov[2][2] - cov[0][2] * cov[0][2],
        cov[0][0] * cov[1][1] - cov[0][1] * cov[0][1],
    ];
    if minors.iter().copied().fold(f64::NEG_INFINITY, f64::max) <= 0.0 {
        return false;
    }
    let Some(normal) = normalized(*average) else {
        return false;
    };
    let mean_sq = points
        .iter()
        .chain(std::iter::once(&points[0]))
        .map(|p| dot(minus(*p, centroid), normal).powi(2))
        .sum::<f64>()
        / count;
    let diagonal_sq: f64 = (0..3)
        .map(|axis| {
            let lo = points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
            let hi = points
                .iter()
                .map(|p| p[axis])
                .fold(f64::NEG_INFINITY, f64::max);
            (hi - lo).powi(2)
        })
        .sum();
    mean_sq <= diagonal_sq / 16.0
}

/// Filtered orientation sign of projected points: the f64
/// determinant when its permanent error bound proves it,
/// otherwise the exact determinant over the same points.
pub(super) fn orient_sign(points: &[[f64; 2]], a: usize, b: usize, c: usize) -> i32 {
    let (pa, pb, pc) = (points[a], points[b], points[c]);
    let (ux, uy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let (vx, vy) = (pc[0] - pa[0], pc[1] - pa[1]);
    let det = ux * vy - uy * vx;
    let bound = 1e-12 * (ux.abs() * vy.abs() + uy.abs() * vx.abs() + det.abs());
    certified(det, bound).unwrap_or_else(|| exact_orient2d_f64(pa, pb, pc))
}

/// Filtered incircle sign for point `d` against triangle
/// `a, b, c` in projected coordinates (positive = inside when
/// the triangle is counter-clockwise), exact on filter failure.
pub(super) fn incircle_sign(points: &[[f64; 2]], a: usize, b: usize, c: usize, d: usize) -> i32 {
    let rel = |index: usize| {
        [
            points[index][0] - points[d][0],
            points[index][1] - points[d][1],
        ]
    };
    let (pa, pb, pc) = (rel(a), rel(b), rel(c));
    let lift = |p: [f64; 2]| p[0] * p[0] + p[1] * p[1];
    let terms = [
        lift(pa) * (pb[0] * pc[1] - pc[0] * pb[1]),
        lift(pb) * (pc[0] * pa[1] - pa[0] * pc[1]),
        lift(pc) * (pa[0] * pb[1] - pb[0] * pa[1]),
    ];
    let det = terms[0] + terms[1] + terms[2];
    let permanent = |p: [f64; 2], q: [f64; 2]| (p[0] * q[1]).abs() + (p[1] * q[0]).abs();
    let bound = 1e-12
        * (lift(pa) * permanent(pb, pc)
            + lift(pb) * permanent(pc, pa)
            + lift(pc) * permanent(pa, pb));
    certified(det, bound)
        .unwrap_or_else(|| exact_incircle_f64(points[a], points[b], points[c], points[d]))
}

fn certified(det: f64, bound: f64) -> Option<i32> {
    if det > bound {
        Some(1)
    } else if det < -bound {
        Some(-1)
    } else {
        None
    }
}

fn normalized(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length_sq = dot(vector, vector);
    if length_sq > 0.0 {
        let length = length_sq.sqrt();
        Some(vector.map(|value| value / length))
    } else {
        None
    }
}
