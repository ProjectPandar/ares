//! The compacted prime tower rod-span penalty (`Arrange.cpp:900-930`).

use super::{Arranger, Item, LARGE_COST_TO_REJECT};

impl Arranger {
    pub(super) fn compacted_tower_penalty(
        &self,
        arena: &[Item],
        item: &Item,
        mut score: f64,
    ) -> f64 {
        if self.params.compacted_tower_growth < 0
            || item.height <= self.params.clearance_height_to_rod
        {
            return score;
        }
        let ibb = item.bounding_box();
        let iy1 = ibb.min.y() + item.inflation();
        let iy2 = ibb.max.y() - item.inflation();
        let rod = super::super::params::scaled_f32(
            self.params.clearance_dist_to_rod as f32,
            self.params.scaling_factor,
        );
        for &index in &self.items {
            let p = &arena[index];
            if p.is_wipe_tower && {
                let tower_bb = p.bounding_box();
                let grown = p.inflation() + self.params.compacted_tower_growth;
                iy1.max(tower_bb.min.y() + grown) - iy2.min(tower_bb.max.y() - grown) < rod
            } {
                score += LARGE_COST_TO_REJECT * 1.2;
            }
        }
        score
    }
}
