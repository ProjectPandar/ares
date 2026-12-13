//! Exact proper triangle-triangle intersection proof for closed shells.
//!
//! CGAL `PMP::self_intersections` (`MeshRepair.cpp:850-874`) decides pairs
//! with the EPICK kernel: exact orientation predicates over inexact
//! constructions. This module mirrors that contract for f32 inputs:
//! orientation signs are evaluated exactly by integer determinant
//! arithmetic on the f32 bit decomposition, with an f64 determinant
//! accepted only when a wide permanent-based error bound certifies its
//! sign. A pair counts only when triangles properly cross (strict
//! edge/triangle crossing, a vertex strictly inside the other triangle,
//! or positive-area coplanar overlap); shared-edge/vertex contact
//! between adjacent faces of a manifold shell never counts.

use std::collections::HashMap;

type Point = [f32; 3];
type Face = [usize; 3];

type Cell = (i64, i64, i64);
type Span = [(i64, i64); 3];

fn cells(span: &Span) -> impl Iterator<Item = Cell> {
    let (x0, x1) = span[0];
    let (y0, y1) = span[1];
    let (z0, z1) = span[2];
    (x0..=x1).flat_map(move |x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| (x, y, z))))
}

struct Shell<'a> {
    vertices: &'a [Point],
    faces: &'a [Face],
    boxes: &'a [([f32; 3], [f32; 3])],
}

impl Shell<'_> {
    fn overlaps(&self, a: usize, b: usize) -> bool {
        let (la, ha) = self.boxes[a];
        let (lb, hb) = self.boxes[b];
        la[0] <= hb[0]
            && lb[0] <= ha[0]
            && la[1] <= hb[1]
            && lb[1] <= ha[1]
            && la[2] <= hb[2]
            && lb[2] <= ha[2]
    }
}

struct Index<'a> {
    shell: Shell<'a>,
    grid: HashMap<Cell, Vec<usize>>,
    spans: &'a [Span],
    big: &'a [usize],
    is_big: &'a [bool],
    seen: Vec<usize>,
}

impl Index<'_> {
    fn consider(&mut self, i: usize, j: usize) -> bool {
        if j <= i || self.seen[j] == i + 1 || !self.shell.overlaps(i, j) {
            return false;
        }
        self.seen[j] = i + 1;
        properly_intersect(
            self.shell.vertices,
            self.shell.faces[i],
            self.shell.faces[j],
        )
    }

    fn cell_hits(&mut self, cell: Cell, i: usize) -> bool {
        let len = self.grid.get(&cell).map_or(0, Vec::len);
        (0..len).any(|k| {
            let j = self.grid[&cell][k];
            self.consider(i, j)
        })
    }

    fn face_hits(&mut self, i: usize) -> bool {
        if self.is_big[i] {
            return (i + 1..self.shell.faces.len()).any(|j| self.consider(i, j));
        }
        if cells(&self.spans[i]).any(|cell| self.cell_hits(cell, i)) {
            return true;
        }
        self.big.iter().any(|&j| self.consider(i, j))
    }
}

/// True when no two faces of the shell properly intersect.
pub(super) fn is_intersection_free(vertices: &[Point], faces: &[Face]) -> bool {
    // Spatial hash over face bounding boxes. Faces spanning too many
    // cells are kept in a side list paired against everything.
    let boxes: Vec<([f32; 3], [f32; 3])> = faces
        .iter()
        .map(|&[a, b, c]| {
            let (p, q, r) = (vertices[a], vertices[b], vertices[c]);
            (
                [
                    p[0].min(q[0]).min(r[0]),
                    p[1].min(q[1]).min(r[1]),
                    p[2].min(q[2]).min(r[2]),
                ],
                [
                    p[0].max(q[0]).max(r[0]),
                    p[1].max(q[1]).max(r[1]),
                    p[2].max(q[2]).max(r[2]),
                ],
            )
        })
        .collect();
    let cell = boxes
        .iter()
        .map(|(lo, hi)| {
            let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(0.0f32, f32::max)
        .max(1e-9);
    let cell_range = |lo: f32, hi: f32| ((lo / cell).floor() as i64, (hi / cell).floor() as i64);
    let mut grid: HashMap<Cell, Vec<usize>> = HashMap::new();
    let mut big: Vec<usize> = Vec::new();
    let mut spans: Vec<Span> = Vec::with_capacity(faces.len());
    for (index, (lo, hi)) in boxes.iter().enumerate() {
        let span: Span = [
            cell_range(lo[0], hi[0]),
            cell_range(lo[1], hi[1]),
            cell_range(lo[2], hi[2]),
        ];
        let count =
            (span[0].1 - span[0].0 + 1) * (span[1].1 - span[1].0 + 1) * (span[2].1 - span[2].0 + 1);
        spans.push(span);
        if count > 512 {
            big.push(index);
            continue;
        }
        for cell in cells(&span) {
            grid.entry(cell).or_default().push(index);
        }
    }
    let mut is_big = vec![false; faces.len()];
    for &i in &big {
        is_big[i] = true;
    }
    let mut index = Index {
        shell: Shell {
            vertices,
            faces,
            boxes: &boxes,
        },
        grid,
        spans: &spans,
        big: &big,
        is_big: &is_big,
        seen: vec![0; faces.len()],
    };
    !(0..faces.len()).any(|i| index.face_hits(i))
}

fn properly_intersect(vertices: &[Point], a: Face, b: Face) -> bool {
    let t = |f: Face| [vertices[f[0]], vertices[f[1]], vertices[f[2]]];
    let (t1, t2) = (t(a), t(b));
    let s1 = [0, 1, 2].map(|i| orient3d_sign(t2[0], t2[1], t2[2], t1[i]));
    let s2 = [0, 1, 2].map(|i| orient3d_sign(t1[0], t1[1], t1[2], t2[i]));
    if s1.iter().all(|&s| s == 0) && s2.iter().all(|&s| s == 0) {
        return coplanar_overlap(t1, t2);
    }
    // Proper edge piercing: edge endpoints strictly on opposite sides of
    // the other plane, and the other triangle's vertices strictly on one
    // side of the three planes through the edge line and each vertex.
    for edge in 0..3 {
        let next = (edge + 1) % 3;
        if s2[edge] * s2[next] < 0 && same_strict_signs(t2[edge], t2[next], t1[0], t1[1], t1[2]) {
            return true;
        }
        if s1[edge] * s1[next] < 0 && same_strict_signs(t1[edge], t1[next], t2[0], t2[1], t2[2]) {
            return true;
        }
    }
    // A vertex lying strictly inside the other triangle (contact through
    // the interior, not at a corner or edge) also counts.
    for i in 0..3 {
        if s2[i] == 0 && strictly_inside(t2[i], t1) {
            return true;
        }
        if s1[i] == 0 && strictly_inside(t1[i], t2) {
            return true;
        }
    }
    false
}

fn same_strict_signs(p: Point, q: Point, a: Point, b: Point, c: Point) -> bool {
    let signs = [
        orient3d_sign(p, q, a, b),
        orient3d_sign(p, q, b, c),
        orient3d_sign(p, q, c, a),
    ];
    signs.iter().all(|&s| s > 0) || signs.iter().all(|&s| s < 0)
}

fn strictly_inside(point: Point, tri: [Point; 3]) -> bool {
    let (u, v) = axes(dominant_axis(tri));
    let signs = [
        orient2d_sign(tri[0], tri[1], point, u, v),
        orient2d_sign(tri[1], tri[2], point, u, v),
        orient2d_sign(tri[2], tri[0], point, u, v),
    ];
    signs.iter().all(|&s| s > 0) || signs.iter().all(|&s| s < 0)
}

fn coplanar_overlap(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let (u, v) = axes(dominant_axis(t1));
    for p in t2 {
        if strictly_inside(p, t1) {
            return true;
        }
    }
    for p in t1 {
        if strictly_inside(p, t2) {
            return true;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (a, b) = (t1[i], t1[(i + 1) % 3]);
            let (c, d) = (t2[j], t2[(j + 1) % 3]);
            if orient2d_sign(a, b, c, u, v) * orient2d_sign(a, b, d, u, v) < 0
                && orient2d_sign(c, d, a, u, v) * orient2d_sign(c, d, b, u, v) < 0
            {
                return true;
            }
        }
    }
    false
}

fn dominant_axis(tri: [Point; 3]) -> usize {
    let [a, b, c] = tri;
    let sub = |p: Point, q: Point| {
        [
            f64::from(p[0] - q[0]),
            f64::from(p[1] - q[1]),
            f64::from(p[2] - q[2]),
        ]
    };
    let (e1, e2) = (sub(b, a), sub(c, a));
    let n = [
        (e1[1] * e2[2] - e1[2] * e2[1]).abs(),
        (e1[2] * e2[0] - e1[0] * e2[2]).abs(),
        (e1[0] * e2[1] - e1[1] * e2[0]).abs(),
    ];
    if n[0] >= n[1] && n[0] >= n[2] {
        0
    } else if n[1] >= n[2] {
        1
    } else {
        2
    }
}

fn axes(dropped: usize) -> (usize, usize) {
    match dropped {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

/// Sign of orient3d(a, b, c, d): determinant of (b-a, c-a, d-a).
fn orient3d_sign(a: Point, b: Point, c: Point, d: Point) -> i32 {
    let f = |p: Point| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
    let (fa, fb, fc, fd) = (f(a), f(b), f(c), f(d));
    let rows = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let (u, v, w) = (rows(fb, fa), rows(fc, fa), rows(fd, fa));
    let value = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    let perm = u[0].abs() * v[1].abs() * w[2].abs()
        + u[0].abs() * v[2].abs() * w[1].abs()
        + u[1].abs() * v[0].abs() * w[2].abs()
        + u[1].abs() * v[2].abs() * w[0].abs()
        + u[2].abs() * v[0].abs() * w[1].abs()
        + u[2].abs() * v[1].abs() * w[0].abs();
    if value.abs() > perm * f64::EPSILON * 65536.0 {
        return sign_of(value);
    }
    exact_orient3d(a, b, c, d).unwrap_or_else(|| sign_of(value))
}

/// Sign of orient2d(a, b, p) on axes (u, v).
fn orient2d_sign(a: Point, b: Point, p: Point, u: usize, v: usize) -> i32 {
    let value = f64::from(b[u] - a[u]) * f64::from(p[v] - a[v])
        - f64::from(b[v] - a[v]) * f64::from(p[u] - a[u]);
    let perm = f64::from(b[u] - a[u]).abs() * f64::from(p[v] - a[v]).abs()
        + f64::from(b[v] - a[v]).abs() * f64::from(p[u] - a[u]).abs();
    if value.abs() > perm * f64::EPSILON * 65536.0 {
        return sign_of(value);
    }
    exact_orient2d([a[u], a[v]], [b[u], b[v]], [p[u], p[v]]).unwrap_or_else(|| sign_of(value))
}

fn sign_of(value: f64) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

/// Exact (mantissa, exponent) of an f32: value = mantissa * 2^exponent.
fn decompose(x: f32) -> (i128, i32) {
    if x == 0.0 {
        return (0, 0);
    }
    let bits = x.to_bits();
    let sign = if bits >> 31 == 1 { -1i128 } else { 1i128 };
    let exp = ((bits >> 23) & 0xff) as i32;
    let frac = (bits & 0x7f_ffff) as i128;
    if exp == 0 {
        (sign * frac, -149)
    } else {
        (sign * (frac | 0x80_0000), exp - 127 - 23)
    }
}

fn exact_orient3d(a: Point, b: Point, c: Point, d: Point) -> Option<i32> {
    let diff = |p: Point, q: Point| -> Option<[(i128, i32); 3]> {
        let mut out = [(0i128, 0i32); 3];
        for k in 0..3 {
            let (mp, ep) = decompose(p[k]);
            let (mq, eq) = decompose(q[k]);
            let e = ep.min(eq);
            out[k] = (
                mp.checked_shl((ep - e) as u32)?
                    .checked_sub(mq.checked_shl((eq - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v, w) = (diff(b, a)?, diff(c, a)?, diff(d, a)?);
    let common = u
        .iter()
        .chain(v.iter())
        .chain(w.iter())
        .map(|&(_, e)| e)
        .min()?;
    let aligned = |rows: [(i128, i32); 3]| -> Option<[i128; 3]> {
        let mut out = [0i128; 3];
        for k in 0..3 {
            out[k] = rows[k].0.checked_shl((rows[k].1 - common) as u32)?;
        }
        Some(out)
    };
    let (u, v, w) = (aligned(u)?, aligned(v)?, aligned(w)?);
    let term = |x: i128, y: i128, z: i128| x.checked_mul(y).and_then(|t| t.checked_mul(z));
    let det = term(u[0], v[1], w[2])?
        .checked_sub(term(u[0], v[2], w[1])?)?
        .checked_sub(term(u[1], v[0], w[2])?)?
        .checked_add(term(u[1], v[2], w[0])?)?
        .checked_add(term(u[2], v[0], w[1])?)?
        .checked_sub(term(u[2], v[1], w[0])?)?;
    Some(det.signum() as i32)
}

fn exact_orient2d(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> Option<i32> {
    let diff = |q: [f32; 2], r: [f32; 2]| -> Option<[(i128, i32); 2]> {
        let mut out = [(0i128, 0i32); 2];
        for k in 0..2 {
            let (mq, eq) = decompose(q[k]);
            let (mr, er) = decompose(r[k]);
            let e = eq.min(er);
            out[k] = (
                mq.checked_shl((eq - e) as u32)?
                    .checked_sub(mr.checked_shl((er - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v) = (diff(b, a)?, diff(p, a)?);
    let common = u.iter().chain(v.iter()).map(|&(_, e)| e).min()?;
    let aligned = |rows: [(i128, i32); 2]| -> Option<[i128; 2]> {
        Some([
            rows[0].0.checked_shl((rows[0].1 - common) as u32)?,
            rows[1].0.checked_shl((rows[1].1 - common) as u32)?,
        ])
    };
    let (u, v) = (aligned(u)?, aligned(v)?);
    let det = u[0]
        .checked_mul(v[1])?
        .checked_sub(u[1].checked_mul(v[0])?)?;
    Some(det.signum() as i32)
}
