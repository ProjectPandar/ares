use std::collections::HashMap;

use super::super::{box_mesh, joined_mesh};

/// Closed box [+-5]^3 with square through-holes along z (each rect is
/// `[x0, y0, x1, y1]`), wound outward. Walls are subdivided on the cap
/// grid lines so every edge is shared by exactly two triangles.
pub(crate) fn box_with_tunnels(rects: &[[f32; 4]]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut xs: Vec<f32> = vec![-5.0, 5.0];
    let mut ys: Vec<f32> = vec![-5.0, 5.0];
    for [x0, y0, x1, y1] in rects {
        xs.extend([*x0, *x1]);
        ys.extend([*y0, *y1]);
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs.dedup();
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ys.dedup();
    let mut builder = TunnelBuilder::default();
    builder.strip_x(&xs, -5.0, (-5.0, 5.0), false);
    builder.strip_x(&xs, 5.0, (-5.0, 5.0), true);
    builder.strip_y(&ys, -5.0, (-5.0, 5.0), false);
    builder.strip_y(&ys, 5.0, (-5.0, 5.0), true);
    for [x0, y0, x1, y1] in rects {
        builder.strip_x(&xs, *y0, (*x0, *x1), true);
        builder.strip_x(&xs, *y1, (*x0, *x1), false);
        builder.strip_y(&ys, *x0, (*y0, *y1), true);
        builder.strip_y(&ys, *x1, (*y0, *y1), false);
    }
    for w in 0..xs.len() - 1 {
        for h in 0..ys.len() - 1 {
            let (x0, x1, y0, y1) = (xs[w], xs[w + 1], ys[h], ys[h + 1]);
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            if rects
                .iter()
                .any(|[rx0, ry0, rx1, ry1]| *rx0 < cx && cx < *rx1 && *ry0 < cy && cy < *ry1)
            {
                continue;
            }
            builder.quad([x0, y0, 5.0], [x1, y0, 5.0], [x1, y1, 5.0], [x0, y1, 5.0]);
            builder.quad(
                [x0, y0, -5.0],
                [x0, y1, -5.0],
                [x1, y1, -5.0],
                [x1, y0, -5.0],
            );
        }
    }
    (builder.vertices, builder.triangles)
}

/// Box with one square through-hole: genus 1, Euler characteristic 0.
pub(crate) fn holed_box() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    box_with_tunnels(&[[-2.0, -2.0, 2.0, 2.0]])
}

/// Box with two square through-holes: genus 2, Euler characteristic -2.
pub(crate) fn double_holed_box() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    box_with_tunnels(&[[-3.5, -1.5, -0.5, 1.5], [0.5, -1.5, 3.5, 1.5]])
}

/// One volume holding a disjoint convex box and a holed box, shifted
/// apart in x (a genus-1 component beside a genus-0 component).
pub(crate) fn box_and_holed_box() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, triangles) = holed_box();
    let shifted = (
        vertices
            .into_iter()
            .map(|[x, y, z]| [x + 11.0, y, z])
            .collect(),
        triangles,
    );
    joined_mesh(vec![
        box_mesh([-16.0, -5.0, -5.0], [-12.0, 5.0, 5.0]),
        shifted,
    ])
}

#[derive(Default)]
struct TunnelBuilder {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[usize; 3]>,
    ids: HashMap<[u32; 3], usize>,
}

impl TunnelBuilder {
    fn vid(&mut self, point: [f32; 3]) -> usize {
        let key = [point[0].to_bits(), point[1].to_bits(), point[2].to_bits()];
        match self.ids.get(&key) {
            Some(&index) => index,
            None => {
                self.vertices.push(point);
                let index = self.vertices.len() - 1;
                self.ids.insert(key, index);
                index
            }
        }
    }

    /// Quad `(a, b, c, d)` wound counter-clockwise seen from outside.
    fn quad(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
        let (ia, ib, ic, id) = (self.vid(a), self.vid(b), self.vid(c), self.vid(d));
        self.triangles.push([ia, ib, ic]);
        self.triangles.push([ia, ic, id]);
    }

    /// Wall strip parallel to the x axis at fixed `y`, between z=-5 and
    /// z=5, subdivided at the grid `xs` inside `[lo, hi]`. `plus_y`
    /// selects the +y-facing winding.
    fn strip_x(&mut self, xs: &[f32], y: f32, range: (f32, f32), plus_y: bool) {
        let (lo, hi) = range;
        let pts: Vec<f32> = xs
            .iter()
            .copied()
            .filter(|x| lo <= *x && *x <= hi)
            .collect();
        for w in 0..pts.len() - 1 {
            let (xa, xb) = (pts[w], pts[w + 1]);
            if plus_y {
                self.quad([xa, y, -5.0], [xa, y, 5.0], [xb, y, 5.0], [xb, y, -5.0]);
            } else {
                self.quad([xa, y, -5.0], [xb, y, -5.0], [xb, y, 5.0], [xa, y, 5.0]);
            }
        }
    }

    /// Wall strip parallel to the y axis at fixed `x`, subdivided at
    /// the grid `ys` inside `[lo, hi]`. `plus_x` selects +x-facing.
    fn strip_y(&mut self, ys: &[f32], x: f32, range: (f32, f32), plus_x: bool) {
        let (lo, hi) = range;
        let pts: Vec<f32> = ys
            .iter()
            .copied()
            .filter(|y| lo <= *y && *y <= hi)
            .collect();
        for h in 0..pts.len() - 1 {
            let (ya, yb) = (pts[h], pts[h + 1]);
            if plus_x {
                self.quad([x, ya, -5.0], [x, yb, -5.0], [x, yb, 5.0], [x, ya, 5.0]);
            } else {
                self.quad([x, ya, -5.0], [x, ya, 5.0], [x, yb, 5.0], [x, yb, -5.0]);
            }
        }
    }
}
