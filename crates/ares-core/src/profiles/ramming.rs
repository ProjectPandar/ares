//! Ramming customization chart (`WipeTowerDialog.cpp:112-235`, `RammingChart.cpp`).

use crate::ostream::ostream;

const LEFT: i32 = 50;
const RIGHT: i32 = 479;
const BOTTOM: i32 = 309;
const RECT_W: f64 = 430.0;
const RECT_H: f64 = 310.0;
const VISIBLE_H: f64 = 60.0;
const SAMPLE: f64 = 0.25;

#[derive(Clone, Debug)]
pub struct Ramming {
    pub width: f32,
    pub spacing: f32,
    pub time: f64,
    pub points: Vec<(f64, f64)>,
}

fn fmt(value: f32) -> String {
    ostream(f64::from(value))
}

impl Ramming {
    /// `WipeTowerDialog.cpp:112-127`: width, spacing, speed samples, `|`, x/y buttons.
    pub fn parse(text: &str) -> Option<Self> {
        let (head, tail) = text.split_once('|').unwrap_or((text, ""));
        let mut values = head.split_whitespace().map(|v| v.parse::<f32>());
        let width = values.next()?.ok()?;
        let spacing = values.next()?.ok()?;
        let mut speeds = 0usize;
        for value in values {
            value.ok()?;
            speeds += 1;
        }
        let mut tokens = tail.split_whitespace().map(|v| v.parse::<f32>());
        let mut points = Vec::new();
        while let (Some(x), Some(y)) = (tokens.next(), tokens.next()) {
            let (Ok(x), Ok(y)) = (x, y) else { break };
            points.push((f64::from(x), f64::from(y)));
        }
        Some(Self {
            width,
            spacing,
            time: f64::from(speeds as f32) * SAMPLE,
            points,
        })
    }

    /// `RammingChart.hpp:35-40`: `x = int(x / 0.25) * 0.25`.
    pub fn set_time(&mut self, seconds: f64) {
        self.time = ((seconds / SAMPLE) as i32) as f64 * SAMPLE;
    }

    /// Drag a point (or with `constant`, every point) to the math height `y`.
    pub fn drag(&mut self, point: usize, y: f64, constant: bool) {
        if constant {
            for p in &mut self.points {
                p.1 = y;
            }
        } else if let Some(p) = self.points.get_mut(point) {
            p.1 = y;
        }
    }

    fn screen(&self, x: f64, y: f64) -> (i32, i32) {
        let sx = ((x * RECT_W / self.time) as i32) + LEFT;
        let sy = BOTTOM - (y * RECT_H / VISIBLE_H) as i32;
        (sx, sy)
    }

    fn screen_to_math(y: i32) -> f64 {
        (f64::from(BOTTOM - y)) * VISIBLE_H / RECT_H
    }

    /// `Chart::recalculate_line` (`RammingChart.cpp:211-310`).
    fn line(&self) -> Vec<i32> {
        let mut pts: Vec<(i32, i32)> = Vec::new();
        for &(x, y) in &self.points {
            let p = self.screen(x, y);
            if let Some(&last) = pts.last()
                && last.0 == p.0
            {
                continue;
            }
            pts.push(p);
            if pts.len() > 1 && pts.last().unwrap().0 > RIGHT {
                pts.pop();
                break;
            }
        }
        let mut out = vec![0i32; (RIGHT - LEFT + 1) as usize];
        if pts.len() < 2 {
            return out;
        }
        pts.sort_by_key(|p| p.0);
        let n = pts.len() - 1;
        let mut diag = vec![2.0f32; n + 1];
        let mut mu = vec![0.0f32; n + 1];
        let mut lambda = vec![0.0f32; n + 1];
        let mut h = vec![0.0f32; n + 1];
        let mut rhs = vec![0.0f32; n + 1];
        for i in 1..=n {
            h[i] = (pts[i].0 - pts[i - 1].0) as f32;
        }
        for i in 1..n {
            mu[i] = h[i] / (h[i] + h[i + 1]);
            lambda[i] = 1.0f32 - mu[i];
            let d1 = (pts[i + 1].0 - pts[i - 1].0) as f32;
            rhs[i] = 6.0f32
                * (((pts[i + 1].1 - pts[i].1) as f32 / (h[i + 1] * d1))
                    - ((pts[i].1 - pts[i - 1].1) as f32 / (h[i] * d1)));
        }
        lambda[0] = 1.0;
        mu[n] = 1.0;
        rhs[0] =
            (6.0f32 / h[1]) * (((pts[0].1 - pts[1].1) as f32 / (pts[0].0 - pts[1].0) as f32) - 0.0);
        rhs[n] = (6.0f32 / h[n])
            * (0.0 - ((pts[n - 1].1 - pts[n].1) as f32 / (pts[n - 1].0 - pts[n].0) as f32));
        for i in 1..=n {
            let multiple = mu[i] / diag[i - 1];
            diag[i] -= multiple * lambda[i - 1];
            rhs[i] -= multiple * rhs[i - 1];
        }
        rhs[n] /= diag[n];
        for i in (0..n).rev() {
            rhs[i] = (rhs[i] - lambda[i] * rhs[i + 1]) / diag[i];
        }
        let mut i = 1usize;
        for (slot, x) in (LEFT..=RIGHT).enumerate() {
            if i < pts.len() - 1 && pts[i].0 < x {
                i += 1;
            }
            let y = if pts[0].0 > x {
                f64::from(pts[0].1 as f32)
            } else if pts[n].0 < x {
                f64::from(pts[n].1 as f32)
            } else {
                let xf = f64::from(x);
                let xi = f64::from(pts[i].0);
                let xp = f64::from(pts[i - 1].0);
                let hi = f64::from(h[i]);
                let r0 = f64::from(rhs[i - 1]);
                let r1 = f64::from(rhs[i]);
                (r0 * (xi - xf).powi(3) + r1 * (xf - xp).powi(3)) / (6.0 * hi)
                    + (f64::from(pts[i - 1].1 as f32) - r0 * hi * hi / 6.0) * (xi - xf) / hi
                    + (f64::from(pts[i].1 as f32) - r1 * hi * hi / 6.0) * (xf - xp) / hi
            };
            let value = (y as f32 as i32).clamp(-1, BOTTOM - 1);
            out[slot] = value;
        }
        out
    }

    /// Volume integration in `recalculate_line` (`RammingChart.cpp:213,302`).
    pub fn volume(&self) -> f32 {
        let mut total = 0.0f32;
        for v in self.line() {
            total += f64::from(BOTTOM - v) as f32
                * (self.time / RECT_W) as f32
                * (VISIBLE_H / RECT_H) as f32;
        }
        total
    }

    /// `Chart::get_ramming_speed(0.25)` (`RammingChart.cpp:312-325`).
    pub fn speeds(&self) -> Vec<f32> {
        let line = self.line();
        let samples = (self.time / SAMPLE).round() as i64;
        let mut out = Vec::new();
        if samples > 0 {
            let n = samples as usize;
            let dx = (line.len() - 1) / n;
            for j in 0..n {
                let left = Self::screen_to_math(line[j * dx]) as f32;
                let right = Self::screen_to_math(line[(j + 1) * dx]) as f32;
                out.push((left + right) / 2.0);
            }
        }
        out
    }

    /// `RammingPanel::get_parameters` (`WipeTowerDialog.cpp:222-235`).
    pub fn text(&self) -> String {
        let mut out = format!("{} {}", fmt(self.width), fmt(self.spacing));
        for speed in self.speeds() {
            out.push(' ');
            out.push_str(&fmt(speed));
        }
        out.push('|');
        for &(x, y) in &self.points {
            out.push(' ');
            out.push_str(&fmt(x as f32));
            out.push(' ');
            out.push_str(&fmt(y as f32));
        }
        out
    }
}
