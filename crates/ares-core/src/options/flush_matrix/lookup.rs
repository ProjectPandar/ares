//! Bounds-safe single-head flush table lookup (`PrintConfig.hpp:2690-2699`).
//!
//! The original splits the flattened table into one block per physical head
//! using `size / nozzle_nums`, then reads `filaments x filaments` entries from
//! that block; entries past a short block are undefined there and treated as
//! zero here until the config-block refusal decides the run.

#[derive(Clone, Copy)]
pub(crate) struct FlushTable<'a> {
    block: &'a [f64],
    width: usize,
}

impl<'a> FlushTable<'a> {
    pub(crate) fn whole(values: &'a [f64], width: usize) -> Self {
        Self {
            block: values,
            width,
        }
    }

    pub(crate) fn head(values: &'a [f64], heads: usize, head: usize, width: usize) -> Self {
        let heads = heads.max(1);
        let len = values.len() / heads;
        let start = len.saturating_mul(head);
        let block = values
            .get(start..start.saturating_add(len))
            .unwrap_or_default();
        Self { block, width }
    }

    pub(crate) fn cell(&self, from: usize, to: usize) -> f64 {
        from.checked_mul(self.width)
            .and_then(|base| base.checked_add(to))
            .and_then(|index| self.block.get(index))
            .copied()
            .unwrap_or(0.0)
    }

    pub(crate) fn cell_f32(&self, from: usize, to: usize) -> f32 {
        self.cell(from, to) as f32
    }
}
