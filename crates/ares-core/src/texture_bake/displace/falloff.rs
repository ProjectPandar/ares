//! Boundary falloff grid (`TextureBakeDisplace.cpp`).

use super::super::math::{Vec3f, norm_f, sub_f};
use super::areas::Areas;

struct ShellSpan {
    c: [i32; 3],
    r: i32,
    dy: i32,
    dz: i32,
    p: Vec3f,
}

struct BoundaryGrid<'a> {
    boundary: &'a [Vec3f],
    lo: [f32; 3],
    span: [f32; 3],
    res: i32,
    cells: Vec<Vec<i32>>,
}

impl BoundaryGrid<'_> {
    fn cell_of(&self, p: Vec3f) -> [i32; 3] {
        let mut c = [0i32; 3];
        for (k, slot) in c.iter_mut().enumerate() {
            *slot = ((p[k] - self.lo[k]) / self.span[k] * (self.res as f32)) as i32;
            *slot = (*slot).clamp(0, self.res - 1);
        }
        c
    }

    fn index(&self, x: i32, y: i32, z: i32) -> usize {
        let r = self.res as usize;
        z as usize * r * r + y as usize * r + x as usize
    }

    fn shell_span(&self, span: ShellSpan, best: &mut f64) {
        for dx in -span.r..=span.r {
            if span.r > 0
                && dx.abs() != span.r
                && span.dy.abs() != span.r
                && span.dz.abs() != span.r
            {
                continue;
            }
            let q = [span.c[0] + dx, span.c[1] + span.dy, span.c[2] + span.dz];
            if q.iter().any(|&v| v < 0 || v >= self.res) {
                continue;
            }
            for &bi in &self.cells[self.index(q[0], q[1], q[2])] {
                let d = f64::from(norm_f(sub_f(self.boundary[bi as usize], span.p)));
                *best = (*best).min(d);
            }
        }
    }

    fn shell(&self, c: [i32; 3], r: i32, best: &mut f64, p: Vec3f) {
        for dz in -r..=r {
            for dy in -r..=r {
                let span = ShellSpan { c, r, dy, dz, p };
                self.shell_span(span, best);
            }
        }
    }

    fn nearest(&self, p: Vec3f, cell_min: f32) -> f64 {
        let c = self.cell_of(p);
        let mut best = f64::MAX;
        for r in 0..self.res {
            self.shell(c, r, &mut best, p);
            if best <= f64::from(r) * f64::from(cell_min) {
                break;
            }
        }
        best
    }
}

pub(super) fn boundary_falloff(
    unique_count: usize,
    areas: &Areas,
    id_pos: &[Vec3f],
    falloff_amount: f32,
) -> Vec<f64> {
    if falloff_amount <= 0.0 || unique_count == 0 {
        return Vec::new();
    }
    let mut falloff = vec![1.0; unique_count];
    let boundary: Vec<Vec3f> = (0..unique_count)
        .filter(|&id| {
            let frac = if areas.total_area[id] > 0.0 {
                areas.masked_area[id] / areas.total_area[id]
            } else {
                0.0
            };
            let on_excl = !areas.excluded_pos.is_empty() && areas.excluded_pos[id] != 0;
            on_excl || (frac > 0.0 && frac < 1.0)
        })
        .map(|id| id_pos[id])
        .collect();
    if boundary.is_empty() {
        return falloff;
    }
    let mut lo = boundary[0];
    let mut hi = boundary[0];
    for p in &boundary {
        for (axis, &value) in p.iter().enumerate() {
            lo[axis] = lo[axis].min(value);
            hi[axis] = hi[axis].max(value);
        }
    }
    let span = std::array::from_fn(|k| (hi[k] - lo[k]).max(1e-6f32));
    let res = ((boundary.len() as f64).cbrt() * 2.0)
        .ceil()
        .clamp(4.0, 128.0) as i32;
    let cell_min = (span[0] / res as f32)
        .min(span[1] / res as f32)
        .min(span[2] / res as f32);
    let mut grid = BoundaryGrid {
        boundary: &boundary,
        lo,
        span,
        res,
        cells: vec![Vec::new(); (res * res * res) as usize],
    };
    for (i, p) in boundary.iter().enumerate() {
        let c = grid.cell_of(*p);
        let index = grid.index(c[0], c[1], c[2]);
        grid.cells[index].push(i as i32);
    }
    let radius = f64::from(falloff_amount);
    for (id, value) in falloff.iter_mut().enumerate() {
        let best = grid.nearest(id_pos[id], cell_min);
        *value = if best == f64::MAX || radius <= 0.0 {
            1.0
        } else {
            (best / radius).clamp(0.0, 1.0)
        };
    }
    falloff
}
