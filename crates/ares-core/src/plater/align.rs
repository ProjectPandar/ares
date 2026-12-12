//! The multi-selection menu's Align/Distribute submenu items for a
//! whole-object selection (`MenuFactory::append_menu_item_align_distribute`,
//! `GUI_Factories.cpp:2420-2476`): "Align left" (-X) at `:2449`, "Align
//! left-right center" (X) at `:2450`, "Align right" (+X) at `:2451`,
//! "Align front" (-Y) at `:2453`, "Align front-back center" (Y) at
//! `:2454` and "Align back" (+Y) at `:2455` share the one upstream
//! `GLGizmoAlignment::align_objects` dispatch (`GLGizmoAlignment.cpp:57-76`)
//! parameterized by the align type: the four extremum aligns ride
//! `align_objects_generic` (`:277-445`), the two in-plane center aligns
//! ride `align_to_center` (`:136-228`).

use super::PlaterSession;
use super::selection;
use super::session::Model;
use crate::SliceError;

/// The extremum (`align_objects_generic`) displacement threshold
/// (`GLGizmoAlignment.cpp:437-439`): smaller shifts do not move. The
/// center path (`align_to_center`, `:221-223`) has no such gate.
const MIN_DISPLACEMENT: f64 = 1e-6;

/// The ported values of the upstream `GLGizmoAlignment::AlignType`:
/// the left (`X_MIN`, `align_to_x_min`, `GLGizmoAlignment.cpp:126-134`),
/// the right (`X_MAX`, `align_to_x_max`, `:116-124`), the front
/// (`Y_MIN`, `align_to_y_min`, `:106-114`), the back (`Y_MAX`,
/// `align_to_y_max`, `:96-104`) and the in-plane centers (`CENTER_X` /
/// `CENTER_Y`, `align_to_center`, `:136-228`). The remaining align types
/// (the Z aligns) and the distributes are deferred.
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
    /// Align left-right center (X): every instance's bbox center moves
    /// to the selection bbox center on X.
    XCenter,
    /// Align front-back center (Y): every instance's bbox center moves
    /// to the selection bbox center on Y.
    YCenter,
}

impl AlignType {
    /// The displacement axis (`displacement.x()` for the X types,
    /// `displacement.y()` for the Y types in `align_to_x_min` /
    /// `align_to_x_max` / `align_to_y_min` / `align_to_y_max`).
    fn axis(self) -> usize {
        match self {
            Self::XMin | Self::XMax | Self::XCenter => 0,
            Self::YMin | Self::YMax | Self::YCenter => 1,
        }
    }

    /// Whether the type aligns to the selection minimum of `bbox.min`
    /// (the `Min` coordinate) rather than the maximum of `bbox.max`.
    /// Meaningless for the center types, which align `bbox.center()`.
    fn is_min(self) -> bool {
        matches!(self, Self::XMin | Self::YMin)
    }

    /// Whether the type is a center align (`CENTER_X` / `CENTER_Y`):
    /// reference and per-instance coordinate are bbox centers
    /// (`align_to_center`), not extrema (`align_objects_generic`).
    fn is_center(self) -> bool {
        matches!(self, Self::XCenter | Self::YCenter)
    }
}

impl PlaterSession {
    /// Aligns a whole-object selection along the type's axis: every
    /// selected instance shifts on that axis by `reference - own
    /// coordinate`. For the extremum types the coordinate is `bbox.min`
    /// on the axis for the min types and `bbox.max` for the max types
    /// and the reference is the extremum of that coordinate over the
    /// selection (`align_objects_generic` objects branch `:411-443`
    /// over `instance_box_in_frame` `:33-44`). For the center types both
    /// are bbox centers: the reference is the union bbox center
    /// (`align_to_center` `:211` over `get_current_coord` `:559-562`)
    /// and each instance moves by `selection_center - own center`
    /// (`:221-223`). Each move is written per instance
    /// (`Selection::translate`, `Selection.cpp:1758-1772`, then the
    /// `GLCanvas3D::do_move` write-back). The other axes are unchanged.
    /// Extremum shifts at or below `MIN_DISPLACEMENT` do not move
    /// (`:437-439`); center shifts translate unconditionally
    /// (`align_to_center` has no gate). Fewer than two selected
    /// instances is rejected (the `can_align` predicate,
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
        let axis = align_type.axis();
        let is_min = align_type.is_min();
        let is_center = align_type.is_center();
        let coordinates: Vec<f64> = boxes
            .iter()
            .map(|(min, max)| match align_type {
                AlignType::XMin | AlignType::YMin => min[axis],
                AlignType::XMax | AlignType::YMax => max[axis],
                AlignType::XCenter | AlignType::YCenter => (min[axis] + max[axis]) * 0.5,
            })
            .collect();
        // The reference is the extremum of the per-instance coordinate
        // (`align_objects_generic` objects branch, `:422-430`) for the
        // extremum types and the union bbox center on the axis
        // (`align_to_center`, `:211`) for the center types.
        let reference = if is_center {
            let lo = boxes
                .iter()
                .map(|(min, _)| min[axis])
                .fold(f64::MAX, f64::min);
            let hi = boxes
                .iter()
                .map(|(_, max)| max[axis])
                .fold(f64::MIN, f64::max);
            (lo + hi) * 0.5
        } else if is_min {
            coordinates.iter().copied().fold(f64::MAX, f64::min)
        } else {
            coordinates.iter().copied().fold(f64::MIN, f64::max)
        };
        for (&key, &coordinate) in instances.iter().zip(&coordinates) {
            let shift = reference - coordinate;
            // The extremum path gates sub-threshold shifts
            // (`align_objects_generic`, `:437-439`); `align_to_center`
            // translates unconditionally (`:221-223`).
            if is_center || shift.abs() > MIN_DISPLACEMENT {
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
