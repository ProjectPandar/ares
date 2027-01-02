//! The "Ramming customization" window of a filament (`WipeTowerDialog.cpp:112-235`, `RammingChart.cpp`).

use serde::{Deserialize, Serialize};

use crate::ostream::ostream;

/// The chart's rectangle at 100 %: the line has one value per pixel column.
const LEFT: i32 = 50;
const RIGHT: i32 = 479;
const BOTTOM: i32 = 309;
const WIDTH: f64 = 430.0;
const HEIGHT: f64 = 310.0;
/// mm³/s over the full height.
const MAX_SPEED: f64 = 60.0;
/// Seconds per speed sample.
const SAMPLE: f64 = 0.25;

/// What the window edits: percentages of the ramming line, the time in samples, the chart's points in s and mm³/s.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Ramming {
    pub width: f32,
    pub spacing: f32,
    pub samples: u32,
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RammingEdit {
    Width {
        percent: f32,
    },
    Spacing {
        percent: f32,
    },
    Time {
        milliseconds: u32,
    },
    /// Moves a point, or with `constant` (Ctrl) every point, to `speed`.
    Drag {
        point: usize,
        speed: f64,
        constant: bool,
    },
}

impl Ramming {
    /// Width, spacing and the speed samples, `|`, then the chart points.
    pub fn parse(text: &str) -> Self {
        let (head, tail) = text.split_once('|').unwrap_or((text, ""));
        let [head, tail] = [head, tail].map(|part| {
            part.split_whitespace()
                .map_while(|token| token.parse::<f32>().ok())
                .collect::<Vec<_>>()
        });
        Self {
            width: head.first().copied().unwrap_or_default(),
            spacing: head.get(1).copied().unwrap_or_default(),
            samples: head.len().saturating_sub(2) as u32,
            points: tail
                .as_chunks()
                .0
                .iter()
                .map(|&[x, y]| (f64::from(x), f64::from(y)))
                .collect(),
        }
    }

    pub fn edit(&mut self, edit: RammingEdit) {
        match edit {
            RammingEdit::Width { percent } => self.width = percent,
            RammingEdit::Spacing { percent } => self.spacing = percent,
            // `Chart::set_xy_range` rounds down (`RammingChart.hpp:35-40`).
            RammingEdit::Time { milliseconds } => self.samples = milliseconds / 250,
            RammingEdit::Drag {
                speed,
                constant: true,
                ..
            } => self.points.iter_mut().for_each(|point| point.1 = speed),
            RammingEdit::Drag { point, speed, .. } => self.points[point].1 = speed,
        }
    }

    fn time(&self) -> f64 {
        f64::from(self.samples) * SAMPLE
    }

    /// The points the line runs through: one per pixel column, up to the right edge.
    fn spline_points(&self) -> Vec<(i32, i32)> {
        let mut points: Vec<(i32, i32)> = Vec::new();
        for (x, y) in &self.points {
            let point = (
                (x * (WIDTH / self.time())) as i32 + LEFT,
                BOTTOM - (y * (HEIGHT / MAX_SPEED)) as i32,
            );
            match points.last() {
                Some(last) if last.0 == point.0 => {}
                Some(_) if point.0 > RIGHT => break,
                _ => points.push(point),
            }
        }
        points.sort_by_key(|point| point.0);
        points
    }

    /// `Chart::recalculate_line`: the height of every pixel column. Empty, which means no ramming, without two
    /// points in reach; the original reads outside its line then.
    pub fn line(&self) -> Vec<i32> {
        if self.samples == 0 {
            return Vec::new();
        }
        let points = self.spline_points();
        if points.len() < 2 {
            return Vec::new();
        }
        let (steps, moments) = spline(&points);
        let last = points.len() - 1;
        let mut right = 1;
        (LEFT..=RIGHT)
            .map(|x| {
                if right < last && points[right].0 < x {
                    right += 1;
                }
                let y = if points[0].0 > x {
                    points[0].1 as f32
                } else if points[last].0 < x {
                    points[last].1 as f32
                } else {
                    let (from, to) = (points[right - 1], points[right]);
                    let (before, after) = (x - from.0, to.0 - x);
                    let (m0, m1, h) = (moments[right - 1], moments[right], steps[right]);
                    // `pow` makes the first term a double, the other two stay floats.
                    let bend = (f64::from(m0) * f64::from(after).powi(3)
                        + f64::from(m1) * f64::from(before).powi(3))
                        / f64::from(6.0 * h);
                    let start = (from.1 as f32 - m0 * h * h / 6.0) * after as f32 / h;
                    let end = (to.1 as f32 - m1 * h * h / 6.0) * before as f32 / h;
                    (bend + f64::from(start) + f64::from(end)) as f32
                };
                (y as i32).clamp(-1, BOTTOM - 1)
            })
            .collect()
    }

    /// The extruded volume in mm³.
    pub fn volume(&self) -> f32 {
        self.line().iter().fold(0.0, |total: f32, height| {
            (f64::from(total)
                + f64::from(BOTTOM - height) * (self.time() / WIDTH) * (MAX_SPEED / HEIGHT))
                as f32
        })
    }

    /// `Chart::get_ramming_speed`: the mean speed of every sample.
    fn speeds(&self) -> Vec<f32> {
        let line = self.line();
        if line.is_empty() {
            return Vec::new();
        }
        let samples = self.samples as usize;
        let step = (line.len() - 1) / samples;
        let speed =
            |sample: usize| (f64::from(BOTTOM - line[sample * step]) * (MAX_SPEED / HEIGHT)) as f32;
        (0..samples)
            .map(|sample| (speed(sample) + speed(sample + 1)) / 2.0)
            .collect()
    }

    /// `RammingPanel::get_parameters`: the text OK stores.
    pub fn text(&self) -> String {
        let number = |value: f32| ostream(f64::from(value));
        let head: Vec<_> = [self.width, self.spacing]
            .into_iter()
            .chain(self.speeds())
            .map(number)
            .collect();
        let points: String = self
            .points
            .iter()
            .map(|&(x, y)| format!(" {} {}", number(x as f32), number(y as f32)))
            .collect();
        format!("{}|{points}", head.join(" "))
    }
}

/// Step widths and second derivatives of the cubic spline that is flat at both ends, in `f32` as the original.
fn spline(points: &[(i32, i32)]) -> (Vec<f32>, Vec<f32>) {
    let last = points.len() - 1;
    let rise = |i: usize| (points[i].1 - points[i - 1].1) as f32;
    let mut steps = vec![0.0f32; last + 1];
    for i in 1..=last {
        steps[i] = (points[i].0 - points[i - 1].0) as f32;
    }
    let mut diagonal = vec![2.0f32; last + 1];
    let mut lower = vec![0.0f32; last + 1];
    let mut upper = vec![0.0f32; last + 1];
    let mut moments = vec![0.0f32; last + 1];
    for i in 1..last {
        let span = (points[i + 1].0 - points[i - 1].0) as f32;
        lower[i] = steps[i] / (steps[i] + steps[i + 1]);
        upper[i] = 1.0 - lower[i];
        moments[i] = 6.0 * (rise(i + 1) / (steps[i + 1] * span) - rise(i) / (steps[i] * span));
    }
    upper[0] = 1.0;
    lower[last] = 1.0;
    moments[0] = (6.0 / steps[1]) * (rise(1) / steps[1]);
    moments[last] = (6.0 / steps[last]) * -(rise(last) / steps[last]);
    for i in 1..=last {
        let factor = lower[i] / diagonal[i - 1];
        diagonal[i] -= factor * upper[i - 1];
        moments[i] -= factor * moments[i - 1];
    }
    moments[last] /= diagonal[last];
    for i in (0..last).rev() {
        moments[i] = (moments[i] - upper[i] * moments[i + 1]) / diagonal[i];
    }
    (steps, moments)
}
