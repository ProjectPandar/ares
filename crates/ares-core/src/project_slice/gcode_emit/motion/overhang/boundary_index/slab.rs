//! 1D axis-slab CSR index for fast `outside_mm` ray-crossing classification.

use super::MmSeg;

pub(super) struct SlabIndex {
    min_v: f64,
    max_v: f64,
    inv_step: f64,
    num_slabs: usize,
    offsets: Vec<u32>,
    entries: Vec<u32>,
}

impl SlabIndex {
    pub(super) fn empty() -> Self {
        Self {
            min_v: f64::INFINITY,
            max_v: f64::NEG_INFINITY,
            inv_step: 0.0,
            num_slabs: 0,
            offsets: Vec::new(),
            entries: Vec::new(),
        }
    }

    pub(super) fn build(segments: &[MmSeg], axis: usize) -> Self {
        if segments.is_empty() {
            return Self::empty();
        }
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for seg in segments {
            let (lo, hi) = seg_axis_range(seg, axis);
            min_v = min_v.min(lo);
            max_v = max_v.max(hi);
        }
        let num_slabs = (segments.len() / 2).clamp(16, 1024);
        let span = max_v - min_v;
        let inv_step = if span > 0.0 {
            (num_slabs as f64) / span
        } else {
            0.0
        };
        let slab_of = |v: f64| (((v - min_v) * inv_step) as usize).min(num_slabs - 1);
        let mut counts = vec![0_u32; num_slabs];
        for seg in segments {
            let (lo, hi) = seg_axis_range(seg, axis);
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
        for (idx, seg) in segments.iter().enumerate() {
            let (lo, hi) = seg_axis_range(seg, axis);
            for slot in &mut cursor[slab_of(lo)..=slab_of(hi)] {
                entries[*slot as usize] = idx as u32;
                *slot += 1;
            }
        }
        Self {
            min_v,
            max_v,
            inv_step,
            num_slabs,
            offsets,
            entries,
        }
    }

    #[inline]
    pub(super) fn bucket(&self, v: f64) -> &[u32] {
        if self.num_slabs == 0 || v < self.min_v || v > self.max_v {
            return &[];
        }
        let b = (((v - self.min_v) * self.inv_step) as usize).min(self.num_slabs - 1);
        let start = self.offsets[b] as usize;
        let end = self.offsets[b + 1] as usize;
        &self.entries[start..end]
    }
}

#[inline]
fn seg_axis_range(seg: &MmSeg, axis: usize) -> (f64, f64) {
    if axis == 0 {
        (seg.ax.min(seg.bx), seg.ax.max(seg.bx))
    } else {
        (seg.ay.min(seg.by), seg.ay.max(seg.by))
    }
}
