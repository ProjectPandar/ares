//! The multi-selection menu's Align/Distribute submenu items for a
//! whole-object selection (`MenuFactory::append_menu_item_align_distribute`,
//! `GUI_Factories.cpp:2420-2476`): "Align left" (-X) at `:2449`, "Align
//! right" (+X) at `:2451`, "Align front" (-Y) at `:2453` and "Align back"
//! (+Y) at `:2455` share the one upstream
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
/// the left (`X_MIN`, `align_to_x_min`, `GLGizmoAlignment.cpp:126-134`),
/// the right (`X_MAX`, `align_to_x_max`, `:116-124`), the front
/// (`Y_MIN`, `align_to_y_min`, `:106-114`) and the back (`Y_MAX`,
/// `align_to_y_max`, `:96-104`). The remaining align types (the centers
/// and the Z aligns) and the distributes are deferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignType {
    /// Align left (-X): the smallest left over the selection.
    XMin,
    /// Align right (+X): the largest right over the selection.
    XMax,
    /// Align front (-Y): the smallest front over the selection.
    YMin,
    /// Align back (+Y): the largest back over the selection.
    YMax,
}

impl AlignType {
    /// The displacement axis (`displacement.x()` for the X types,
    /// `displacement.y()` for the Y types in `align_to_x_min` /
    /// `align_to_x_max` / `align_to_y_min` / `align_to_y_max`).
    fn axis(self) -> usize {
        match self {
            Self::XMin | Self::XMax => 0,
            Self::YMin | Self::YMax => 1,
        }
    }

    /// Whether the type aligns to the selection minimum of `bbox.min`
    /// (the `Min` coordinate) rather than the maximum of `bbox.max`.
    fn is_min(self) -> bool {
        matches!(self, Self::XMin | Self::YMin)
    }
}

impl PlaterSession {
    /// Aligns a whole-object selection along the type's axis: every
    /// selected instance shifts on that axis by `reference - own
    /// coordinate`, where the coordinate is `bbox.min` on the axis for
    /// the min types and `bbox.max` for the max types and the reference
    /// is the extremum of that coordinate over the selection
    /// (`align_objects_generic` objects branch `:411-443` over
    /// `instance_box_in_frame` `:33-44`), each move written per
    /// instance (`Selection::translate`, `Selection.cpp:1758-1772`, then
    /// the `GLCanvas3D::do_move` write-back). The other axes are
    /// unchanged and the instance attaining the reference does not move.
    /// Fewer than two selected instances is rejected (the `can_align`
    /// predicate, `GLGizmoAlignment.cpp:533-536`); the selection must sit
    /// on one plate, like multi-object Center.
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
        let axis = align_type.axis();
        let is_min = align_type.is_min();
        let coordinates: Vec<f64> = boxes
            .iter()
            .map(|(min, max)| if is_min { min[axis] } else { max[axis] })
            .collect();
        let reference = if is_min {
            coordinates.iter().copied().fold(f64::MAX, f64::min)
        } else {
            coordinates.iter().copied().fold(f64::MIN, f64::max)
        };
        for (&key, &coordinate) in instances.iter().zip(&coordinates) {
            let shift = reference - coordinate;
            if shift.abs() > MIN_DISPLACEMENT {
                let mut displacement = [0.0; 3];
                displacement[axis] = shift;
                selection::translate(&mut self.project, key, displacement);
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
