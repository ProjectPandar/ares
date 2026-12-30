//! Whose slots the session's slot edits belong to. OrcaSlicer edits one list of filament presets
//! and one project config in place, stores them for the printer (`PresetBundle::export_selections`,
//! `PresetBundle.cpp:4465-4560`) and loads another printer's when it is chosen
//! (`update_selections`, `:4147-4250`, from `Tab::select_preset`, `Tab.cpp:7782-7784`). See
//! `docs/architecture/web-selected-filament-slots.md`.

use super::{FilamentSlots, PlaterSession};

impl PlaterSession {
    /// The caller's selection holds the slots with every edit made so far.
    pub(super) fn take_over_slots(&mut self) -> FilamentSlots {
        self.slot_changes.clear();
        self.filament_slots()
    }

    /// Other presets replace the opened project's own, whose slot edits wait for them.
    pub(super) fn leave_project_slots(&mut self) -> FilamentSlots {
        self.project_slot_changes = Some(std::mem::take(&mut self.slot_changes));
        self.filament_slots()
    }

    /// The opened project's own presets are selected again, with their slot edits.
    pub(super) fn return_to_project_slots(&mut self) -> FilamentSlots {
        if let Some(edits) = self.project_slot_changes.take() {
            self.slot_changes = edits;
        }
        self.filament_slots()
    }
}
