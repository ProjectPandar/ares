//! The multi-selection menu's Align/Distribute submenu items for a
//! whole-object selection (`MenuFactory::append_menu_item_align_distribute`,
//! `GUI_Factories.cpp:2420-2476`): "Align front" (-Y) at `:2453` and
//! "Align back" (+Y) at `:2455` share the one upstream
//! `GLGizmoAlignment::align_objects_generic` path parameterized by the
//! align type.

use super::PlaterSession;
use super::selection;
use super::session::Model;
use crate::SliceError;

/// The `align_objects_generic` displacement threshold
/// (`GLGizmoAlignment.cpp:437-439`): smaller shifts do not move.
const MIN_DISPLACEMENT: f64 = 1e-6;

/// The ported values of the upstream `GLGizmoAlignment::AlignType`:
/// the front (`Y_MIN`, `align_to_y_min`, `GLGizmoAlignment.cpp:106-114`)
/// and the back (`Y_MAX`, `align_to_y_max`, `:96-104`). The remaining
/// align types and the distributes are deferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignType {
    /// Align front (-Y): the smallest front over the selection.
    YMin,
    /// Align back (+Y): the largest back over the selection.
    YMax,
}

impl PlaterSession {
    /// Aligns a whole-object selection along Y: every selected instance
    /// shifts in Y by `reference - own coordinate`, where the coordinate
    /// is `bbox.min.y` for the front and `bbox.max.y` for the back and
    /// the reference is the extremum of that coordinate over the
    /// selection (`align_objects_generic` objects branch `:411-443`
    /// over `instance_box_in_frame` `:33-44`), each move written per
    /// instance (`Selection::translate`, `Selection.cpp:1758-1772`, then
    /// the `GLCanvas3D::do_move` write-back). X and Z are unchanged and
    /// the instance attaining the reference does not move. Fewer than
    /// two selected instances is rejected (the `can_align` predicate,
    /// `GLGizmoAlignment.cpp:533-536`); the selection must sit on one
    /// plate, like multi-object Center.
    pub fn align(&mut self, objects: &[usize], align_type: AlignType) -> Result<(), SliceError> {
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
        let coordinates: Vec<f64> = boxes
            .iter()
            .map(|(min, max)| match align_type {
                AlignType::YMin => min[1],
                AlignType::YMax => max[1],
            })
            .collect();
        let reference = match align_type {
            AlignType::YMin => coordinates.iter().copied().fold(f64::MAX, f64::min),
            AlignType::YMax => coordinates.iter().copied().fold(f64::MIN, f64::max),
        };
        for (&key, &coordinate) in instances.iter().zip(&coordinates) {
            let displacement_y = reference - coordinate;
            if displacement_y.abs() > MIN_DISPLACEMENT {
                selection::translate(&mut self.project, key, [0.0, displacement_y, 0.0]);
                self.plates
                    .notify_instance_update(&Model(&mut self.project), key);
            }
        }
        Ok(())
    }

    /// Aligns a whole-object selection to the front, the `Y_MIN` call
    /// of [`align`](Self::align).
    pub fn align_front(&mut self, objects: &[usize]) -> Result<(), SliceError> {
        self.align(objects, AlignType::YMin)
    }
}
