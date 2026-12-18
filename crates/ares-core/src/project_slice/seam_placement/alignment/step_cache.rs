//! Generation-invalidated per-candidate step cache for `find_seam_string`.

use super::LayerPlan;

#[derive(Clone, Copy)]
pub(super) struct StepCacheSlot {
    pub(super) target_gen: u32,
    pub(super) max_dist_bits: u32,
    pub(super) next_cand: u32,
    pub(super) single_perim: u32,
}

pub(super) struct StepCache {
    pub(super) layer_base: Vec<u32>,
    pub(super) layer_gen: Vec<u32>,
    pub(super) slots: Vec<StepCacheSlot>,
}

impl StepCache {
    pub(super) fn new(layers: &[LayerPlan]) -> Self {
        let mut layer_base = Vec::with_capacity(layers.len());
        let mut total = 0_u32;
        for layer in layers {
            layer_base.push(total);
            total += layer.candidates.points.len() as u32;
        }
        Self {
            layer_base,
            layer_gen: vec![1_u32; layers.len()],
            slots: vec![
                StepCacheSlot {
                    target_gen: 0,
                    max_dist_bits: 0,
                    next_cand: u32::MAX,
                    single_perim: u32::MAX,
                };
                total as usize * 2
            ],
        }
    }

    #[inline]
    pub(super) fn invalidate_layers(&mut self, seam_string: &[(usize, usize)]) {
        for &(layer_idx, _) in seam_string {
            self.layer_gen[layer_idx] = self.layer_gen[layer_idx].wrapping_add(1).max(1);
        }
    }
}
