//! AGG `rasterizer_cells_aa` cell accumulation (`agg_rasterizer_cells_aa.h`).

use super::{DX_LIMIT, SUBPIXEL_MASK, SUBPIXEL_SCALE, SUBPIXEL_SHIFT};

/// Accumulate `area`/`cover` for polygon edges (a `rasterizer_cells_aa`
/// outline), flushing completed runs directly into scanline buckets `0..grid_h`.
/// Insertion order within a scanline is irrelevant because `sweep_scanline`
/// sorts per scanline and sums duplicate `x` entries.
pub(super) struct Outline {
    pub(super) rows: Vec<Vec<(i32, i64, i64)>>,
    // Running cell the AGG accumulator writes into (`m_curr_cell`).
    curr_x: i32,
    curr_y: i32,
    curr_cover: i64,
    curr_area: i64,
}

impl Outline {
    pub(super) fn new(grid_h: usize) -> Self {
        Self {
            rows: vec![Vec::new(); grid_h],
            curr_x: i32::MAX,
            curr_y: i32::MAX,
            curr_cover: 0,
            curr_area: 0,
        }
    }

    #[inline]
    fn flush_curr(&mut self) {
        if (self.curr_area | self.curr_cover) != 0 {
            if self.curr_y >= 0 && (self.curr_y as usize) < self.rows.len() {
                self.rows[self.curr_y as usize].push((
                    self.curr_x,
                    self.curr_area,
                    self.curr_cover,
                ));
            }
            self.curr_cover = 0;
            self.curr_area = 0;
        }
    }

    pub(super) fn finish(&mut self) {
        self.flush_curr();
    }

    /// `set_curr_cell` + `add_curr_cell` (`agg_rasterizer_cells_aa.h:190-208`):
    /// flush the running cell when coordinates change and move to `(x, y)`.
    #[inline]
    fn set_curr_cell(&mut self, x: i32, y: i32) {
        if ((self.curr_x ^ x) | (self.curr_y ^ y)) != 0 {
            self.flush_curr();
            self.curr_x = x;
            self.curr_y = y;
        }
    }

    #[inline]
    fn add_cover_area(&mut self, cover: i64, area: i64) {
        self.curr_cover += cover;
        self.curr_area += area;
    }

    /// `render_hline` (`agg_rasterizer_cells_aa.h:212-289`).
    fn render_hline(&mut self, ey: i32, (x1, y1): (i32, i32), (x2, y2): (i32, i32)) {
        let mut ex1 = x1 >> SUBPIXEL_SHIFT;
        let ex2 = x2 >> SUBPIXEL_SHIFT;
        let fx1 = x1 & SUBPIXEL_MASK;
        let fx2 = x2 & SUBPIXEL_MASK;

        // Trivial case: horizontal segment inside one cell.
        if y1 == y2 {
            self.set_curr_cell(ex2, ey);
            return;
        }

        // Single cell.
        if ex1 == ex2 {
            let delta = (y2 - y1) as i64;
            self.add_cover_area(delta, (fx1 + fx2) as i64 * delta);
            return;
        }

        let mut p = ((SUBPIXEL_SCALE - fx1) as i64) * ((y2 - y1) as i64);
        let mut first = SUBPIXEL_SCALE;
        let mut incr = 1i32;
        let mut dx = x2 as i64 - x1 as i64;
        if dx < 0 {
            p = (fx1 as i64) * ((y2 - y1) as i64);
            first = 0;
            incr = -1;
            dx = -dx;
        }

        let mut delta = p / dx;
        let mut m = p % dx;
        if m < 0 {
            delta -= 1;
            m += dx;
        }
        self.add_cover_area(delta, (fx1 + first) as i64 * delta);
        ex1 += incr;
        self.set_curr_cell(ex1, ey);
        let mut y1 = y1 as i64 + delta;

        if ex1 != ex2 {
            let p = (SUBPIXEL_SCALE as i64) * ((y2 as i64) - y1 + delta);
            let lift = p / dx;
            let rem = p % dx;
            let (lift, rem) = if rem < 0 {
                (lift - 1, rem + dx)
            } else {
                (lift, rem)
            };
            m -= dx;
            while ex1 != ex2 {
                let delta = next_delta(&mut m, lift, rem, dx);
                self.add_cover_area(delta, (SUBPIXEL_SCALE as i64) * delta);
                y1 += delta;
                ex1 += incr;
                self.set_curr_cell(ex1, ey);
            }
        }
        let delta = y2 as i64 - y1;
        self.add_cover_area(delta, (fx2 + SUBPIXEL_SCALE - first) as i64 * delta);
    }

    /// `line` (`agg_rasterizer_cells_aa.h:295-433`).
    pub(super) fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let dx = x2 as i64 - x1 as i64;
        if dx >= DX_LIMIT || dx <= -DX_LIMIT {
            let cx = ((x1 as i64 + x2 as i64) >> 1) as i32;
            let cy = ((y1 as i64 + y2 as i64) >> 1) as i32;
            self.line(x1, y1, cx, cy);
            self.line(cx, cy, x2, y2);
            return;
        }

        let mut dy = y2 as i64 - y1 as i64;
        let ex1 = x1 >> SUBPIXEL_SHIFT;
        let mut ey1 = y1 >> SUBPIXEL_SHIFT;
        let ey2 = y2 >> SUBPIXEL_SHIFT;
        let fy1 = y1 & SUBPIXEL_MASK;
        let fy2 = y2 & SUBPIXEL_MASK;

        self.set_curr_cell(ex1, ey1);

        if ey1 == ey2 {
            self.render_hline(ey1, (x1, fy1), (x2, fy2));
            return;
        }

        // Vertical line.
        let mut incr = 1i32;
        if dx == 0 {
            let ex = x1 >> SUBPIXEL_SHIFT;
            let two_fx = ((x1 - (ex << SUBPIXEL_SHIFT)) << 1) as i64;
            let mut first = SUBPIXEL_SCALE;
            if dy < 0 {
                first = 0;
                incr = -1;
            }
            let delta = (first - fy1) as i64;
            self.add_cover_area(delta, two_fx * delta);
            ey1 += incr;
            self.set_curr_cell(ex, ey1);
            let delta = (first + first - SUBPIXEL_SCALE) as i64;
            let area = two_fx * delta;
            while ey1 != ey2 {
                // Native assigns a fresh local cell, then sums visits in the sweep.
                self.add_cover_area(delta, area);
                ey1 += incr;
                self.set_curr_cell(ex, ey1);
            }
            let delta = (fy2 - SUBPIXEL_SCALE + first) as i64;
            self.add_cover_area(delta, two_fx * delta);
            return;
        }

        // General: several hlines.
        let mut p = ((SUBPIXEL_SCALE - fy1) as i64) * dx;
        let mut first = SUBPIXEL_SCALE;
        if dy < 0 {
            p = (fy1 as i64) * dx;
            first = 0;
            incr = -1;
            dy = -dy;
        }
        let mut delta = p / dy;
        let mut m = p % dy;
        if m < 0 {
            delta -= 1;
            m += dy;
        }
        let mut x_from = x1 as i64 + delta;
        self.render_hline(ey1, (x1, fy1), (x_from as i32, first));
        ey1 += incr;
        self.set_curr_cell((x_from >> SUBPIXEL_SHIFT as i64) as i32, ey1);

        if ey1 != ey2 {
            let p = (SUBPIXEL_SCALE as i64) * dx;
            let mut lift = p / dy;
            let mut rem = p % dy;
            if rem < 0 {
                lift -= 1;
                rem += dy;
            }
            m -= dy;
            while ey1 != ey2 {
                let delta = next_delta(&mut m, lift, rem, dy);
                let x_to = x_from + delta;
                self.render_hline(
                    ey1,
                    (x_from as i32, SUBPIXEL_SCALE - first),
                    (x_to as i32, first),
                );
                x_from = x_to;
                ey1 += incr;
                self.set_curr_cell((x_from >> SUBPIXEL_SHIFT as i64) as i32, ey1);
            }
        }
        self.render_hline(ey1, (x_from as i32, SUBPIXEL_SCALE - first), (x2, fy2));
    }
}

fn next_delta(m: &mut i64, lift: i64, rem: i64, divisor: i64) -> i64 {
    let mut delta = lift;
    *m += rem;
    if *m >= 0 {
        *m -= divisor;
        delta += 1;
    }
    delta
}
