//! CDT2 phase for quadrilateral holes (`MeshRepair.cpp:827-831`
//! entry, CGAL `Triangulate_hole_polyline.h` phase steps 1–7):
//! fitted-plane planarity from the fan average normal at the
//! cycle start, simplicity in projection, Delaunay diagonal in
//! the fitted projection, and the literal validity predicate.
//! Orientation and incircle signs over the projected f64 points
//! use the filtered-predicate pattern: an f64 determinant with a
//! wide permanent error bound, then exact evaluation over the
//! same points when the filter cannot prove the sign —
//! certification never decides a refusal. Loops with more than
//! four points stay refused (general CDT dispatch is a later slice).

use super::self_intersection::exact::{exact_incircle_f64, exact_orient2d_f64};
use super::{Face, Vertex, cross, dot, minus, quad};

/// The CDT2 patch for a four-point loop, or `None` when the phase
/// fails any step (planarity, simplicity, certified predicates,
/// validity) — upstream then falls through to its dynamic
/// program, which this port does not yet admit.
pub(super) fn quad_patch_cdt2(
    vertices: &[Vertex],
    faces: &[Face],
    ring: &[usize],
) -> Option<Vec<Face>> {
    if ring.len() != 4 {
        return None;
    }
    let ring = quad::rotated_to_first_boundary_target(faces, ring)?;
    let points: Vec<[f64; 3]> = ring
        .iter()
        .map(|&vertex| vertices[vertex].map(f64::from))
        .collect();
    let average = average_normal(&points)?;
    if !planar(&points, &average) {
        return None;
    }
    // Projection basis as in `fill_planar_region`
    // (`MeshRepair.cpp:696`): right-handed with the average normal.
    let normal = normalized(average)?;
    let helper = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let e1 = normalized(cross(normal, helper))?;
    let e2 = cross(normal, e1);
    let projected: Vec<[f64; 2]> = points.iter().map(|&p| [dot(p, e1), dot(p, e2)]).collect();
    let signs = [
        orient_sign(&projected, 0, 1, 2),
        orient_sign(&projected, 1, 2, 3),
        orient_sign(&projected, 2, 3, 0),
        orient_sign(&projected, 3, 0, 1),
    ];
    if signs.contains(&0) {
        return None;
    }
    let diagonal = delaunay_diagonal(&projected, &signs)?;
    let existing = quad::existing_edges(faces, &ring);
    let triangles: [(usize, usize, usize); 2] = match diagonal {
        Diagonal::Ac => [(0, 1, 2), (0, 2, 3)],
        Diagonal::Bd => [(0, 1, 3), (1, 2, 3)],
    };
    if triangles
        .iter()
        .any(|&tri| !quad::triangle_valid_sorted(&points, &existing, tri))
    {
        return None;
    }
    let face = |a: usize, b: usize, c: usize| [ring[a], ring[b], ring[c]];
    Some(match diagonal {
        Diagonal::Ac => vec![face(0, 1, 2), face(0, 2, 3)],
        Diagonal::Bd => vec![face(1, 2, 3), face(3, 0, 1)],
    })
}

enum Diagonal {
    Ac,
    Bd,
}

/// Fan average normal from the cycle start point: unnormalized
/// fan crosses, sign-flipped to the lexicographically positive
/// side, summed and divided by their count (CGAL `normal()`).
fn average_normal(points: &[[f64; 3]]) -> Option<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut count = 0usize;
    for i in 1..3 {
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
fn orient_sign(points: &[[f64; 2]], a: usize, b: usize, c: usize) -> i32 {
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
fn incircle_sign(points: &[[f64; 2]], a: usize, b: usize, c: usize, d: usize) -> i32 {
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
    let bound = 1e-12 * terms.iter().map(|term| term.abs()).sum::<f64>();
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

/// The Delaunay diagonal of the projected quadrilateral: for a
/// convex projection the diagonal whose opposite vertex lies
/// outside the other triangle's circumcircle; for a concave
/// projection the reflex-to-opposite diagonal. Alternating
/// signs mean the projection self-intersects.
fn delaunay_diagonal(points: &[[f64; 2]], signs: &[i32; 4]) -> Option<Diagonal> {
    let same = signs.iter().all(|&sign| sign == signs[0]);
    if same {
        // Diagonal (0,2) is Delaunay exactly when point 3 lies
        // outside the circumcircle of (0,1,2); test it on the
        // counter-clockwise ordering of that triangle.
        let (a, b, c) = if signs[0] > 0 { (0, 1, 2) } else { (0, 2, 1) };
        let inside = incircle_sign(points, a, b, c, 3);
        return Some(if inside > 0 {
            Diagonal::Bd
        } else {
            Diagonal::Ac
        });
    }
    // Concave: exactly one triangle orientation carries the
    // minority sign; its middle vertex is the reflex vertex and
    // the diagonal from it to the opposite vertex stays inside.
    let minority = (0..4).find(|&index| {
        signs[index] != signs[(index + 1) % 4]
            && signs[index] != signs[(index + 2) % 4]
            && signs[index] != signs[(index + 3) % 4]
    })?;
    let reflex = (minority + 1) % 4;
    Some(match reflex % 2 {
        0 => Diagonal::Ac,
        _ => Diagonal::Bd,
    })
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
