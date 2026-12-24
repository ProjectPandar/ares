//! CGAL 6.2 Triangulate_hole_polyline.h:1190–1271, unrestricted search.

use std::collections::HashMap;

use super::{Face, Vertex, cdt2, cross, minus, quad};

type Point = [f64; 3];

#[derive(Clone, Copy)]
struct Patch {
    // Lexicographic order: minimize the worst bend, then total area.
    weight: (f64, f64),
    apex: Option<usize>,
}

pub(super) fn fill(
    vertices: &[Vertex],
    faces: &[Face],
    ring: &[usize],
    points: &[Point],
    existing: &[(usize, usize)],
) -> Option<Vec<Face>> {
    let border = opposite_points(vertices, faces, ring)?;
    let best = solve(points, &border, existing);
    cdt2::trace(ring, |i, k| best[i][k]?.apex)
}

/// Whole-space polyline search traced in `Tracer_polyline_incomplete`
/// order (`Triangulate_hole_polyline.h:1190-1271, 530-566`).
pub(in super::super) fn polyline_fill(
    points: &[Point],
    third_points: &[Point],
    existing: &[(usize, usize)],
) -> Option<Vec<[usize; 3]>> {
    let best = solve(points, third_points, existing);
    trace_polyline(points.len(), |i, k| best[i][k]?.apex)
}

fn solve(
    points: &[Point],
    border: &[Point],
    existing: &[(usize, usize)],
) -> Vec<Vec<Option<Patch>>> {
    let n = points.len();
    let mut best = vec![vec![None; n]; n];
    for (i, row) in best.iter_mut().enumerate().take(n - 1) {
        row[i + 1] = Some(Patch {
            weight: (0.0, 0.0),
            apex: None,
        });
    }
    for span in 2..n {
        for i in 0..n - span {
            let k = i + span;
            best[i][k] = best_patch((i, k), points, border, existing, &best);
        }
    }
    best
}

fn trace_polyline(
    n: usize,
    mut apex: impl FnMut(usize, usize) -> Option<usize>,
) -> Option<Vec<[usize; 3]>> {
    let mut stack = vec![(0usize, n - 1)];
    let mut out = Vec::new();
    while let Some((first, second)) = stack.pop() {
        if first + 1 == second {
            continue;
        }
        let la = apex(first, second)?;
        out.push([first, la, second]);
        stack.push((first, la));
        stack.push((la, second));
    }
    Some(out)
}

fn best_patch(
    (i, k): (usize, usize),
    points: &[Point],
    border: &[Point],
    existing: &[(usize, usize)],
    best: &[Vec<Option<Patch>>],
) -> Option<Patch> {
    let mut winner: Option<Patch> = None;
    for m in i + 1..k {
        let (Some(left), Some(right)) = (best[i][m], best[m][k]) else {
            continue;
        };
        if !quad::triangle_valid_sorted(points, existing, (i, m, k)) {
            continue;
        }
        let a = points[i];
        let b = points[m];
        let c = points[k];
        let ab = left.apex.map_or(border[i], |v| points[v]);
        let bc = right.apex.map_or(border[m], |v| points[v]);
        let mut angle = bend(a, b, c, ab).max(bend(b, c, a, bc));
        // A parent accounts for the third edge except at the root.
        if i == 0 && k + 1 == points.len() {
            angle = angle.max(bend(c, a, b, border[k]));
        }
        let normal = cross(minus(b, a), minus(c, a));
        let area = (scalar(normal, normal) / 4.0).sqrt();
        let weight = (
            left.weight.0.max(right.weight.0).max(angle),
            left.weight.1 + right.weight.1 + area,
        );
        if winner.is_none_or(|old| weight < old.weight) {
            winner = Some(Patch {
                weight,
                apex: Some(m),
            });
        }
    }
    winner
}

/// Q[i] is the opposite point on the mesh side of the edge from P[i]
/// to P[i+1] (Triangulate_hole_polygon_mesh.h:128–139).
pub(super) fn opposite_points(
    vertices: &[Vertex],
    faces: &[Face],
    ring: &[usize],
) -> Option<Vec<Point>> {
    let mut edges: HashMap<_, _> = ring
        .iter()
        .enumerate()
        .map(|(i, &v)| ((ring[(i + 1) % ring.len()], v), i))
        .collect();
    let mut points = vec![[0.0; 3]; ring.len()];
    for &[a, b, c] in faces {
        for (from, to, other) in [(a, b, c), (b, c, a), (c, a, b)] {
            if let Some(i) = edges.remove(&(from, to)) {
                points[i] = vertices[other].map(f64::from);
            }
        }
        if edges.is_empty() {
            return Some(points);
        }
    }
    None
}

// Keep CGAL's order of operations for exact weight ties.
fn scalar(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Kernel/function_objects.h:1021–1082 and the normal-angle conversion
/// in Triangulate_hole_polyline.h:275–299.
pub(super) fn bend(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let ab = minus(b, a);
    let abac = cross(ab, minus(c, a));
    let abad = cross(ab, minus(d, a));
    let y = scalar(ab, ab).sqrt() * scalar(abac, abad);
    let z = scalar(cross(ab, abac), abad);
    180.0 - (z.atan2(y) * 180.0 / std::f64::consts::PI).abs()
}
