//! The multi-selection menu's "Align front" (-Y) item of the
//! Align/Distribute submenu (`MenuFactory::append_menu_item_align_distribute`,
//! `GUI_Factories.cpp:2420-2476`, item at `:2453`).

use super::PlaterSession;
use super::selection;
use super::session::Model;
use crate::SliceError;

/// The `align_objects_generic` displacement threshold
/// (`GLGizmoAlignment.cpp:437-439`): smaller shifts do not move.
const MIN_DISPLACEMENT: f64 = 1e-6;

impl PlaterSession {
    /// Aligns a whole-object selection to the front: every selected
    /// instance shifts in Y by `reference - own bbox.min.y`, where the
    /// reference is the smallest front over the selection
    /// (`GLGizmoAlignment::align_to_y_min`, `GLGizmoAlignment.cpp:106-114`
    /// → `align_objects_generic` objects branch `:411-443` over
    /// `instance_box_in_frame` `:33-44`), each move written per instance
    /// (`Selection::translate`, `Selection.cpp:1758-1772`, then the
    /// `GLCanvas3D::do_move` write-back). X and Z are unchanged and the
    /// instance attaining the reference does not move. Fewer than two
    /// selected instances is rejected (the `can_align` predicate,
    /// `GLGizmoAlignment.cpp:533-536`); the selection must sit on one
    /// plate, like multi-object Center.
    pub fn align_front(&mut self, objects: &[usize]) -> Result<(), SliceError> {
        let instances = self.selected_instances(objects)?;
        if instances.len() < 2 {
            return Err(SliceError::InvalidInput(
                "aligning requires at least two selected instances".to_string(),
            ));
        }
        self.selection_plate(&instances)?;
        let boxes: Vec<_> = instances
            .iter()
            .map(|&key| selection::instance_bounding_box(&self.project, key))
            .collect();
        if boxes
            .iter()
            .any(|(min, max)| min.iter().zip(max).any(|(lo, hi)| lo > hi))
        {
            return Err(SliceError::InvalidInput(
                "selected objects have no model-part volume".to_string(),
            ));
        }
        let reference = boxes.iter().map(|(min, _)| min[1]).fold(f64::MAX, f64::min);
        for (&key, (min, _)) in instances.iter().zip(&boxes) {
            let displacement_y = reference - min[1];
            if displacement_y.abs() > MIN_DISPLACEMENT {
                selection::translate(&mut self.project, key, [0.0, displacement_y, 0.0]);
                self.plates
                    .notify_instance_update(&Model(&mut self.project), key);
            }
        }
        Ok(())
    }
}
