//! Edit Mixed Filament's OK (`Sidebar::edit_mixed_filament`, `slic3r/GUI/Plater.cpp:5188-5343`).
//! See `docs/architecture/web-mixed-filament-edit.md`.

use super::{FilamentSlots, PlaterSession, SlotEdit};
use crate::SliceError;

/// A two-component mixed slot's new physical slots and whole percentages, written in place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MixedEdit {
    /// 0-based.
    pub(crate) slot: usize,
    pub(crate) components: [i32; 2],
    pub(crate) ratios: [i32; 2],
}

impl PlaterSession {
    /// Accepts what the two-component dialog returns: two distinct physical slots and whole percentages, typed
    /// (10 to 90) or as the slot stored them.
    pub(super) fn edit_mixed_slot(
        &mut self,
        slot: i32,
        components: [i32; 2],
        ratios: [i32; 2],
    ) -> Result<FilamentSlots, SliceError> {
        let slots = self.project.filament_slots();
        let at = |slot: i32| (slot > 0).then(|| slots.get(slot as usize - 1)).flatten();
        let editable = at(slot).is_some_and(|slot| {
            slot.is_mixed && !slot.mixed_gradient && slot.components.len() == 2
        });
        if !editable
            || !components
                .into_iter()
                .all(|slot| at(slot).is_some_and(|slot| !slot.is_mixed))
            || components[0] == components[1]
            || ratios.iter().any(|&ratio| ratio < 0)
        {
            return Err(SliceError::InvalidInput(
                "Mixed filament edit is not available".into(),
            ));
        }
        let edit = MixedEdit {
            slot: slot as usize - 1,
            components,
            ratios,
        };
        self.project.apply_mixed_edit(edit)?;
        self.slot_changes.push(SlotEdit::Mixed(edit));
        Ok(self.filament_slots())
    }
}
