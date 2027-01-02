//! Shared slot insert/remove remapping for filament edits and coloured import.

use super::{PlaterSession, SlotChange};

impl PlaterSession {
    /// Applies a slot insert/remove to every reference: model configs and
    /// paint, plate sequences/grouping, and the session's pending edits.
    pub(crate) fn remap_slot_change(&mut self, change: SlotChange) {
        self.project.remap_slot_references(change);
        for sequences in self
            .plates
            .plates
            .iter_mut()
            .filter_map(|plate| plate.sequences.as_mut())
        {
            change.remap_order(&mut sequences.first_layer, true);
            for range in &mut sequences.other_layers {
                change.remap_order(&mut range.order, false);
            }
        }
        for grouping in self
            .plates
            .plates
            .iter_mut()
            .filter_map(|plate| plate.grouping.as_mut())
        {
            if let Some(maps) = &mut grouping.maps {
                change.remap_map(maps, 1, 1);
            }
        }
        for slot in self.filament_edits.values_mut().flatten() {
            *slot = change.assignment(*slot, 1);
        }
        for (key, paint) in &mut self.paint_edits {
            if key.2 != crate::PaintChannel::Color {
                continue;
            }
            paint.remap_states(|state| {
                u8::try_from(change.assignment(i32::from(state), 0)).unwrap_or_default()
            });
        }
        self.slot_remaps.push(change);
    }
}
