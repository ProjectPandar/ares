//! An undo/redo snapshot of the plater: what `UndoRedo::StackImpl::take_snapshot` saves of the
//! `Model` and the `PartPlateList` (`slic3r/Utils/UndoRedo.cpp:937-975`), and what
//! `load_snapshot` (`:1009-1089`) restores. The stack of snapshots is the caller's.

use std::collections::BTreeMap;

use super::PlaterSession;
use super::arrange_job::TowerPositions;
use super::plate_list::PlateList;
use crate::project::{ModelSnapshot, SlotOptionsSnapshot};

pub struct PlaterSnapshot {
    model: ModelSnapshot,
    filament: super::FilamentEdits,
    paint: super::PaintEdits,
    slot_changes: Vec<super::SlotEdit>,
    slot_options: SlotOptionsSnapshot,
    next_filament_colour: usize,
    plates: PlateList,
    arrange_orders: BTreeMap<(u32, u32), i32>,
    wipe_tower: Option<TowerPositions>,
    current_plate: usize,
}

impl PlaterSession {
    pub fn snapshot(&self) -> PlaterSnapshot {
        PlaterSnapshot {
            model: self.project.model_snapshot(),
            filament: self.filament_edits.clone(),
            paint: self.paint_edits.clone(),
            slot_changes: self.slot_changes.clone(),
            slot_options: self.project.slot_options_snapshot(),
            next_filament_colour: self.next_filament_colour,
            plates: self.plates.clone(),
            arrange_orders: self.arrange_orders.clone(),
            wipe_tower: self.wipe_tower.clone(),
            current_plate: self.current_plate,
        }
    }

    pub fn load_snapshot(&mut self, snapshot: &PlaterSnapshot) {
        self.layer_height_brush = None;
        self.project.load_model_snapshot(&snapshot.model);
        self.filament_edits.clone_from(&snapshot.filament);
        self.paint_edits.clone_from(&snapshot.paint);
        self.slot_changes.clone_from(&snapshot.slot_changes);
        self.project.restore_slot_options(&snapshot.slot_options);
        self.next_filament_colour = snapshot.next_filament_colour;
        self.plates.clone_from(&snapshot.plates);
        self.arrange_orders.clone_from(&snapshot.arrange_orders);
        self.wipe_tower.clone_from(&snapshot.wipe_tower);
        self.current_plate = snapshot.current_plate;
    }
}
