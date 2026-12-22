//! The multi-selection menu's Align/Distribute submenu items for a
//! whole-object selection (`MenuFactory::append_menu_item_align_distribute`,
//! `GUI_Factories.cpp:2420-2476`): "Align left" (-X) at `:2449`, "Align
//! left-right center" (X) at `:2450`, "Align right" (+X) at `:2451`,
//! "Align front" (-Y) at `:2453`, "Align front-back center" (Y) at
//! `:2454`, "Align back" (+Y) at `:2455`, "Align bottom" (-Z) at
//! `:2457`, "Align top-bottom center" (Z) at `:2458` and "Align top"
//! (+Z) at `:2459` share the one upstream
//! `GLGizmoAlignment::align_objects` dispatch (`GLGizmoAlignment.cpp:57-76`)
//! parameterized by the align type: the six extremum aligns ride
//! `align_objects_generic` (`:277-445`), the three center aligns
//! ride `align_to_center` (`:136-228`). The Z aligns carry
//! the Auto-Drop gate of `get_items_count` (`:749-750`): refused
//! while any selected object has Auto-Drop on. "Distribute left-right" (X) at
//! `:2445`, "Distribute front-back" (Y) at `:2446` and "Distribute
//! top-bottom" (Z) at `:2447` share the one
//! upstream `GLGizmoAlignment::distribute_objects` dispatch
//! (`GLGizmoAlignment.cpp:78-94`) parameterized by the distribute type:
//! `distribute_x`/`distribute_y`/`distribute_z` (`:249-274`) ride
//! `distribute_objects_generic` (`:447-531`).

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
/// `align_to_y_max`, `:96-104`), the bottom (`Z_MIN`, `align_to_z_min`,
/// `:239-248`), the top (`Z_MAX`, `align_to_z_max`, `:229-238`) and the
/// centers (`CENTER_X` / `CENTER_Y` / `CENTER_Z`, `align_to_center`,
/// `:136-228`); the distributes have their own [`DistributeType`].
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
    /// Align bottom (-Z): the smallest bottom over the selection.
    ZMin,
    /// Align top (+Z): the largest top over the selection.
    ZMax,
    /// Align top-bottom center (Z): every instance's bbox center moves
    /// to the selection bbox center on Z.
    ZCenter,
}

impl AlignType {
    /// The displacement axis (`displacement.x()` for the X types,
    /// `displacement.y()` for the Y types, `displacement.z()` for the
    /// Z types in `align_to_x_min` / `align_to_x_max` / `align_to_y_min` /
    /// `align_to_y_max` / `align_to_z_min` / `align_to_z_max`).
    fn axis(self) -> usize {
        match self {
            Self::XMin | Self::XMax | Self::XCenter => 0,
            Self::YMin | Self::YMax | Self::YCenter => 1,
            Self::ZMin | Self::ZMax | Self::ZCenter => 2,
        }
    }

    /// Whether the type aligns to the selection minimum of `bbox.min`
    /// (the `Min` coordinate) rather than the maximum of `bbox.max`.
    /// Meaningless for the center types, which align `bbox.center()`.
    fn is_min(self) -> bool {
        matches!(self, Self::XMin | Self::YMin | Self::ZMin)
    }

    /// Whether the type is a center align (`CENTER_X` / `CENTER_Y` /
    /// `CENTER_Z`): reference and per-instance coordinate are bbox centers
    /// (`align_to_center`), not extrema (`align_objects_generic`).
    fn is_center(self) -> bool {
        matches!(self, Self::XCenter | Self::YCenter | Self::ZCenter)
    }

    /// Whether the type is a Z align (`Z_MIN` / `CENTER_Z` / `Z_MAX`):
    /// the `is_z` types of `get_items_count` (`GLGizmoAlignment.cpp:737-738`)
    /// that carry the Auto-Drop gate (`:749-750`).
    fn is_z(self) -> bool {
        matches!(self, Self::ZMin | Self::ZMax | Self::ZCenter)
    }
}

/// The reference box an align targets (`align_parent`,
/// `GLGizmoAlignment.cpp:57`): the selection itself (the object
/// menu, `GUI_Factories.cpp:2429-2435`) or the plate holding it
/// (the Move gizmo panel's last reference mode,
/// `GizmoObjectManipulation.cpp:954-975`, `:1009`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignParent {
    /// Align within the selection: the reference is the selection
    /// extremum (or union centre) and each instance shifts by its
    /// own amount (`can_align(type, false)`, `:533-536`).
    Selection,
    /// Align to the holding plate: the reference is the plate box
    /// (boundary `get_parent_box` `:664-691`) and every instance
    /// shifts by the one shared displacement
    /// (`can_align(type, true)`, `:533-536`).
    Plate,
}

impl PlaterSession {
    /// Aligns a whole-object selection along the type's axis
    /// against the `parent` reference box. In selection mode every
    /// selected instance shifts on that axis by
    /// `reference - own coordinate`. For the extremum types the
    /// coordinate is `bbox.min` on the axis for the min types and
    /// `bbox.max` for the max types and the reference is the
    /// extremum of that coordinate over the selection
    /// (`align_objects_generic` objects branch `:411-443` over
    /// `instance_box_in_frame` `:33-44`). For the center types both
    /// are bbox centers: the reference is the union bbox center
    /// (`align_to_center` `:211` over `get_current_coord`
    /// `:544-568`) and each instance moves by
    /// `selection_center - own center` (`:221-223`). Each move is
    /// written per instance (`Selection::translate`,
    /// `Selection.cpp:1758-1772`, then the `GLCanvas3D::do_move`
    /// write-back). The other axes are unchanged. Extremum shifts
    /// at or below `MIN_DISPLACEMENT` do not move (`:437-439`);
    /// center shifts translate unconditionally (`align_to_center`
    /// has no gate). Fewer than two selected instances is rejected
    /// (the `can_align` predicate, `GLGizmoAlignment.cpp:533-536`).
    /// There is no plate constraint in selection mode:
    /// `can_align` counts through `get_items_count(type, false)`
    /// (`:719-764`), whose same-plate check (`:752-761`) sits only
    /// in the `align_parent` branch, so a selection spanning plates
    /// aligns as one set, like `distribute` below. The Z types
    /// additionally refuse while any selected object has Auto-Drop
    /// on (the `is_z` gate in `get_items_count`, `:749-750`):
    /// Auto-Drop is one bool per object upstream (loaded from
    /// object metadata, else the legacy build item,
    /// `bbs_3mf.cpp:2263-2270`), read here the way export derives
    /// the object-wide carrier (the first instance's flag). The
    /// refusal returns the same error as the `< 2` `can_align ==
    /// false` case. With Auto-Drop off no post-move drop re-grounds
    /// the result (`GLCanvas3D::do_move`'s drop is gated on the
    /// same flag, `GLCanvas3D.cpp:5768`), so the direct translate
    /// is the whole mutation for every type here.
    ///
    /// In plate mode the reference is the holding plate's box
    /// (`get_parent_box` non-parts branch, `:664-691`): every
    /// selected instance must sit on the one plate holding the
    /// selection (the `:752-761` same-plate check, first instance's
    /// plate) and the six X/Y types are the only reachable ones
    /// (`is_z && align_parent` refuses at `:740-741`). One selected
    /// instance suffices (`can_align(type, true)`). The reference
    /// coordinate is the parent box's min/max/centre on the axis
    /// (`get_current_coord` `:544-568` over `get_parent_box`), the
    /// current coordinate the same over the union bbox, and every
    /// selected instance shifts by the one shared displacement
    /// (the align_parent objects branches `:317-325` extremum,
    /// `:174-179` centre), gated exactly as in selection mode.
    /// The parent box is the plate's `plate_box` (`plate_list.rs`,
    /// the `PartPlate::get_build_volume` port) at its origin with
    /// `max.z` taken from the union bbox (`:685`) and every axis
    /// inset by 0.1 (`:686-688`).
    pub fn align(
        &mut self,
        objects: &[usize],
        align_type: AlignType,
        parent: AlignParent,
    ) -> Result<(), SliceError> {
        let instances = self.selected_instances(objects)?;
        let refusal = || {
            SliceError::InvalidInput(
                "aligning requires at least two selected instances".to_string(),
            )
        };
        // The holding plate for plate mode (`get_parent_box` reads
        // the first selected instance's plate, `:672-683`); `None`
        // in selection mode and when the check below refuses.
        let plate = match parent {
            AlignParent::Selection => None,
            AlignParent::Plate => {
                if align_type.is_z() {
                    return Err(refusal());
                }
                let first = self.plates.holding_plate(instances[0]);
                match first {
                    Some(held)
                        if instances
                            .iter()
                            .all(|&key| self.plates.holding_plate(key) == Some(held)) =>
                    {
                        Some(held)
                    }
                    _ => return Err(refusal()),
                }
            }
        };
        let any_auto_drop = self.selected_auto_drop_on(&instances);
        if (parent == AlignParent::Selection && instances.len() < 2)
            || (align_type.is_z() && any_auto_drop)
        {
            return Err(refusal());
        }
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
                AlignType::XMin | AlignType::YMin | AlignType::ZMin => min[axis],
                AlignType::XMax | AlignType::YMax | AlignType::ZMax => max[axis],
                AlignType::XCenter | AlignType::YCenter | AlignType::ZCenter => {
                    (min[axis] + max[axis]) * 0.5
                }
            })
            .collect();
        // The reference coordinate over a box: the selection
        // extremum or union centre in selection mode (`:422-430`,
        // `:211`), the parent box coordinate in plate mode
        // (`get_current_coord` over `get_parent_box`, `:282-283`,
        // `:143-144,174`).
        let reference = if let Some(held) = plate {
            let (mut lo, mut hi) = self.plates.plate_box(self.plates.plates[held].origin);
            hi[2] = boxes.iter().map(|(_, max)| max[2]).fold(f64::MIN, f64::max);
            for axis in 0..3 {
                lo[axis] += 0.1;
                hi[axis] -= 0.1;
            }
            match align_type {
                AlignType::XMin | AlignType::YMin | AlignType::ZMin => lo[axis],
                AlignType::XMax | AlignType::YMax | AlignType::ZMax => hi[axis],
                AlignType::XCenter | AlignType::YCenter | AlignType::ZCenter => {
                    (lo[axis] + hi[axis]) * 0.5
                }
            }
        } else if is_center {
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
        // The union bbox coordinate on the axis (`big_bb`), the
        // plate mode's current coordinate (`:317`, `:174`).
        let union = if is_center {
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
            boxes
                .iter()
                .map(|(min, _)| min[axis])
                .fold(f64::MAX, f64::min)
        } else {
            boxes
                .iter()
                .map(|(_, max)| max[axis])
                .fold(f64::MIN, f64::max)
        };
        for (&key, &coordinate) in instances.iter().zip(&coordinates) {
            // Plate mode shifts by the one shared displacement
            // (`reference - union coordinate`, `:317-322`,
            // `:174-178`); selection mode shifts per instance.
            let shift = match plate {
                Some(_) => reference - union,
                None => reference - coordinate,
            };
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

    /// Aligns a whole-object selection to the front, the `Y_MIN`
    /// selection call of [`align`](Self::align).
    pub fn align_front(&mut self, objects: &[usize]) -> Result<(), SliceError> {
        self.align(objects, AlignType::YMin, AlignParent::Selection)
    }

    /// Whether any selected object has Auto-Drop on: the Z Auto-Drop
    /// condition of `get_items_count` (`GLGizmoAlignment.cpp:749-750`),
    /// shared by `align` and `distribute` so the two operations read it
    /// identically. Auto-Drop is one bool per object upstream (loaded
    /// from object metadata, else the legacy build item,
    /// `bbs_3mf.cpp:2263-2270`), read here the way export derives the
    /// object-wide carrier (the first instance's flag).
    fn selected_auto_drop_on(&self, instances: &[(usize, usize)]) -> bool {
        let mut objects: Vec<usize> = Vec::new();
        let mut any_auto_drop = false;
        for &(object, _) in instances {
            if !objects.contains(&object) {
                objects.push(object);
                any_auto_drop |= self.project.objects()[object]
                    .instances()
                    .first()
                    .is_none_or(crate::ProjectInstance::auto_drop);
            }
        }
        any_auto_drop
    }
}

#[path = "align/distribute.rs"]
mod distribute;

pub use distribute::DistributeType;

#[path = "align/parts.rs"]
mod parts;

pub use parts::{PartsAlign, PartsSelectionMode};
