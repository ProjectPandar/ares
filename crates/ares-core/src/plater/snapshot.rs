//! An undo/redo snapshot of the plater: what `UndoRedo::StackImpl::take_snapshot` saves of the
//! `Model` and the `PartPlateList` (`slic3r/Utils/UndoRedo.cpp:937-981`), and what
//! `load_snapshot` (`:1009-1089`) restores. No slot edit takes one, and loading one leaves the
//! slots, the project config and the next Add colour as they are (`Plater::priv::undo_redo_to`,
//! `slic3r/GUI/Plater.cpp:15415-15554`). The stack of snapshots is the caller's.

use std::collections::BTreeMap;

use super::PlaterSession;
use super::arrange_job::TowerPositions;
use super::plate_list::PlateList;
use crate::project::ModelSnapshot;

pub struct PlaterSnapshot {
    model: ModelSnapshot,
    filament: super::FilamentEdits,
    paint: super::PaintEdits,
    slot_remaps: Vec<super::SlotChange>,
    plates: PlateList,
    arrange_orders: BTreeMap<(u32, u32), i32>,
    wipe_tower: Option<TowerPositions>,
    cut_plane: Option<super::CutPlaneEdit>,
    current_plate: usize,
    brim_ears: Option<crate::brim_ears::BrimEarsEdit>,
}

impl PlaterSession {
    pub fn snapshot(&self) -> PlaterSnapshot {
        PlaterSnapshot {
            model: self.project.model_snapshot(),
            filament: self.filament_edits.clone(),
            paint: self.paint_edits.clone(),
            slot_remaps: self.slot_remaps.clone(),
            plates: self.plates.clone(),
            arrange_orders: self.arrange_orders.clone(),
            wipe_tower: self.wipe_tower.clone(),
            cut_plane: self.cut_plane.clone(),
            current_plate: self.current_plate,
            brim_ears: self.brim_ears.clone(),
        }
    }

    pub fn load_snapshot(&mut self, snapshot: &PlaterSnapshot) {
        self.layer_height_brush = None;
        self.project.load_model_snapshot(&snapshot.model);
        self.filament_edits.clone_from(&snapshot.filament);
        self.paint_edits.clone_from(&snapshot.paint);
        self.paint_selectors.clear();
        self.slot_remaps.clone_from(&snapshot.slot_remaps);
        let shape = self.plates.shape_bounds();
        self.plates.clone_from(&snapshot.plates);
        self.plates.keep_shape(shape);
        if !self.plates.same_bed(&snapshot.plates)
            && let Ok(config) =
                crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig::new(
                    self.project.settings(),
                )
        {
            let _ = self.plates.recheck_outside(&self.project, &config);
        }
        self.arrange_orders.clone_from(&snapshot.arrange_orders);
        self.wipe_tower.clone_from(&snapshot.wipe_tower);
        self.cut_plane.clone_from(&snapshot.cut_plane);
        self.current_plate = snapshot.current_plate;
        self.spiral_vase_notices.clear();
        self.tower_move_notices.clear();
        self.brim_ears.clone_from(&snapshot.brim_ears);
    }
}
