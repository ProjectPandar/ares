// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

//! Compact 4-ary max-heap for Clipper2's scanline priority queue
//! (`clipper.engine.h`: `scanline_list_`, `InsertScanline`, `PopScanline`).

#[derive(Debug, Default)]
pub(crate) struct ScanlineHeap {
    data: Vec<i64>,
    /// 1-slot dedup cache: whenever `Some(v)`, `v` is guaranteed present in `data`.
    last_pushed: Option<i64>,
}

impl ScanlineHeap {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.data.clear();
        self.last_pushed = None;
    }

    #[inline]
    pub(crate) fn insert(&mut self, y: i64) {
        if self.last_pushed == Some(y) || self.data.first() == Some(&y) {
            return;
        }
        self.push(y);
    }

    #[inline]
    pub(crate) fn push(&mut self, y: i64) {
        self.last_pushed = Some(y);
        let mut idx = self.data.len();
        self.data.push(y);
        while idx > 0 {
            let parent = (idx - 1) >> 2;
            let pv = self.data[parent];
            if y <= pv {
                break;
            }
            self.data[idx] = pv;
            idx = parent;
        }
        self.data[idx] = y;
    }

    #[inline]
    pub(crate) fn pop_unique(&mut self) -> Option<i64> {
        let y = self.pop_one()?;
        while self.data.first() == Some(&y) {
            let _ = self.pop_one();
        }
        if self.last_pushed == Some(y) {
            self.last_pushed = None;
        }
        Some(y)
    }

    #[inline]
    fn pop_one(&mut self) -> Option<i64> {
        let top = *self.data.first()?;
        let last = self.data.pop()?;
        let len = self.data.len();
        if len == 0 {
            return Some(top);
        }
        let mut idx = 0;
        while let Some((best, best_val)) = self.best_child(idx, len) {
            if last >= best_val {
                break;
            }
            self.data[idx] = best_val;
            idx = best;
        }
        self.data[idx] = last;
        Some(top)
    }

    #[inline]
    fn best_child(&self, idx: usize, len: usize) -> Option<(usize, i64)> {
        let c0 = (idx << 2) + 1;
        if c0 >= len {
            return None;
        }
        let mut best = c0;
        let mut best_val = self.data[c0];
        let c1 = c0 + 1;
        if c1 < len && self.data[c1] > best_val {
            best = c1;
            best_val = self.data[c1];
        }
        let c2 = c0 + 2;
        if c2 < len && self.data[c2] > best_val {
            best = c2;
            best_val = self.data[c2];
        }
        let c3 = c0 + 3;
        if c3 < len && self.data[c3] > best_val {
            best = c3;
            best_val = self.data[c3];
        }
        Some((best, best_val))
    }
}

#[cfg(test)]
mod tests {
    use super::ScanlineHeap;
    use std::collections::BinaryHeap;

    #[test]
    fn scanline_heap_matches_binary_heap_deduped_order() {
        let mut heap = ScanlineHeap::new();
        let mut ref_heap = BinaryHeap::new();
        let values = [
            0_i64,
            10,
            10,
            -5,
            i64::MAX,
            i64::MIN,
            42,
            42,
            7,
            3,
            99,
            -5,
            1000,
            1000,
            1000,
            1,
            2,
            3,
            4,
            5,
            99,
            -100,
        ];
        for &v in &values {
            heap.insert(v);
            ref_heap.push(v);
        }
        let mut reinjected = false;
        loop {
            let got = heap.pop_unique();
            let expected = ref_heap.pop();
            assert_eq!(got, expected);
            let Some(y) = expected else {
                break;
            };
            while ref_heap.peek() == Some(&y) {
                let _ = ref_heap.pop();
            }
            if y == 42 && !reinjected {
                // Re-insert a popped value and a smaller duplicate after the pop.
                reinjected = true;
                heap.insert(42);
                heap.insert(7);
                ref_heap.push(42);
                ref_heap.push(7);
            }
        }
    }
}
