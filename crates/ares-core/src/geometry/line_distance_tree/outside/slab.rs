//! 1D axis-slab CSR index for fast `outside` / `outside_mm` ray-crossing classification.

use crate::geometry::{Line, Point};

pub(in crate::geometry::line_distance_tree) struct AxisSlabs {
    min_i64: i64,
    max_i64: i64,
    min_u: f64,
    max_u: f64,
    inv_step: f64,
    num_slabs: usize,
    offsets: Vec<u32>,
    entries: Vec<u32>,
}

impl AxisSlabs {
    fn empty() -> Self {
        Self {
            min_i64: i64::MAX,
            max_i64: i64::MIN,
            min_u: f64::INFINITY,
            max_u: f64::NEG_INFINITY,
            inv_step: 0.0,
            num_slabs: 0,
            offsets: Vec::new(),
            entries: Vec::new(),
        }
    }

    pub(super) fn build(lines: &[Line], other_coordinate: usize) -> Self {
        let mut min_i64 = i64::MAX;
        let mut max_i64 = i64::MIN;
        let mut active_count = 0_usize;
        for line in lines {
            let a = point_coordinate(line.a, other_coordinate);
            let b = point_coordinate(line.b, other_coordinate);
            if a == b {
                continue;
            }
            active_count += 1;
            min_i64 = min_i64.min(a.min(b));
            max_i64 = max_i64.max(a.max(b));
        }
        if active_count == 0 {
            return Self::empty();
        }
        let min_u = (min_i64 as f64).next_down().next_down();
        let max_u = (max_i64 as f64).next_up().next_up();
        let num_slabs = (active_count / 2).clamp(16, 2048);
        let span = max_u - min_u;
        let inv_step = if span > 0.0 && span.is_finite() {
            (num_slabs as f64) / span
        } else {
            0.0
        };
        let slab_of = |u: f64| -> usize {
            if u <= min_u {
                0
            } else if u >= max_u {
                num_slabs - 1
            } else {
                (((u - min_u) * inv_step) as usize).min(num_slabs - 1)
            }
        };
        let mut counts = vec![0_u32; num_slabs];
        for line in lines {
            let a = point_coordinate(line.a, other_coordinate);
            let b = point_coordinate(line.b, other_coordinate);
            if a == b {
                continue;
            }
            let lo = (a.min(b) as f64).next_down().next_down();
            let hi = (a.max(b) as f64).next_up().next_up();
            for slot in &mut counts[slab_of(lo)..=slab_of(hi)] {
                *slot += 1;
            }
        }
        let mut offsets = Vec::with_capacity(num_slabs + 1);
        offsets.push(0);
        let mut total = 0_u32;
        for &c in &counts {
            total += c;
            offsets.push(total);
        }
        let mut cursor = offsets[..num_slabs].to_vec();
        let mut entries = vec![0_u32; total as usize];
        for (idx, line) in lines.iter().enumerate() {
            let a = point_coordinate(line.a, other_coordinate);
            let b = point_coordinate(line.b, other_coordinate);
            if a == b {
                continue;
            }
            let lo = (a.min(b) as f64).next_down().next_down();
            let hi = (a.max(b) as f64).next_up().next_up();
            for slot in &mut cursor[slab_of(lo)..=slab_of(hi)] {
                entries[*slot as usize] = idx as u32;
                *slot += 1;
            }
        }
        Self {
            min_i64,
            max_i64,
            min_u,
            max_u,
            inv_step,
            num_slabs,
            offsets,
            entries,
        }
    }

    #[inline]
    pub(super) fn bucket_i64(&self, value: i64) -> &[u32] {
        if self.num_slabs == 0 || value < self.min_i64 || value >= self.max_i64 {
            return &[];
        }
        self.bucket_unscaled(value as f64)
    }

    #[inline]
    pub(super) fn bucket_mm(&self, value: f64, scale: f64) -> Option<&[u32]> {
        if !(scale > 0.0 && scale.is_finite() && value.is_finite()) {
            return None;
        }
        if self.num_slabs == 0 {
            return Some(&[]);
        }
        let min_mm = self.min_i64 as f64 * scale;
        let max_mm = self.max_i64 as f64 * scale;
        if value < min_mm || value >= max_mm {
            return Some(&[]);
        }
        Some(self.bucket_unscaled(value / scale))
    }

    #[inline]
    fn bucket_unscaled(&self, u: f64) -> &[u32] {
        let b = if u <= self.min_u {
            0
        } else if u >= self.max_u {
            self.num_slabs - 1
        } else {
            (((u - self.min_u) * self.inv_step) as usize).min(self.num_slabs - 1)
        };
        let start = self.offsets[b] as usize;
        let end = self.offsets[b + 1] as usize;
        &self.entries[start..end]
    }
}

#[inline]
pub(super) fn point_coordinate(point: Point, coordinate: usize) -> i64 {
    if coordinate == 0 {
        point.x()
    } else {
        point.y()
    }
}
