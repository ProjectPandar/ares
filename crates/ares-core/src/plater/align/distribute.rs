//! The distribute half of the Align/Distribute operations
//! (`distribute_objects`, `GLGizmoAlignment.cpp:78-94`): the three
//! menu items of `MenuFactory::append_menu_item_align_distribute`
//! (`GUI_Factories.cpp:2445-2447`) ride `distribute_objects_generic`
//! (`:447-531`), parameterized by [`DistributeType`].

use super::super::PlaterSession;
use super::super::selection;
use super::super::session::Model;
use super::MIN_DISPLACEMENT;
use crate::SliceError;

impl PlaterSession {
    /// Distributes a whole-object selection equally along the type's
    /// axis: the selected instances are sorted by bbox center on the
    /// axis (`distribute_objects_generic` objects branch `:508-511`
    /// over `get_selected_objects_info` `:594-619` and
    /// `instance_box_in_frame` `:33-44`; the coordinate is
    /// `obj.center.x()` for `DISTRIBUTE_X` (`distribute_x`, `:258-266`),
    /// `obj.center.y()` for `DISTRIBUTE_Y` (`distribute_y`, `:249-257`) or
    /// `obj.center.z()` for `DISTRIBUTE_Z` (`distribute_z`, `:267-274`)),
    /// `min_coord`/`max_coord` are the first/last sorted
    /// centers and `interval = (max_coord - min_coord) / (n - 1)`
    /// (`:513-516`), and only the interior entries (`i = 1..n-2`,
    /// `:517-526`) move, to `min_coord + i * interval`, when the offset
    /// exceeds `1e-6` (`:522`). The endpoints never move. Each move is
    /// written per instance (`apply_transformation`, `:704-707` =
    /// `Selection::translate`, then the `GLCanvas3D::do_move`
    /// write-back). The other axes are unchanged. Fewer than three
    /// selected instances is rejected (the `can_distribute` predicate,
    /// `GLGizmoAlignment.cpp:538-542`, and the objects-branch check at
    /// `:500`). There is no plate constraint: `can_distribute` counts
    /// through `get_items_count(type, false)` (`:719-764`), whose
    /// same-plate check (`:752-761`) sits only in the `align_parent`
    /// branch, so a selection spanning plates distributes as one set.
    /// The Z type additionally refuses while any selected object has
    /// Auto-Drop on (the `is_z` condition in `get_items_count`,
    /// `:749-750`, read through the same `selected_auto_drop_on`
    /// predicate as `align`); the refusal returns the same error as
    /// the `< 3` `can_distribute == false` case, and with Auto-Drop
    /// off no post-move drop re-grounds the result
    /// (`GLCanvas3D.cpp:5768`, same flag).
    /// An instance with no model-part volume keeps the upstream
    /// empty-box center (the origin): `instance_box_in_frame`
    /// (`:33-44`) merges only model parts into the default zero box
    /// (`BoundingBox.hpp:24`) and `get_selected_objects_info`
    /// (`:594-619`) imposes no rejection; here the empty box
    /// (`f64::MAX`/`f64::MIN` per axis) likewise midpoints to 0.0.
    pub fn distribute(
        &mut self,
        objects: &[usize],
        distribute_type: DistributeType,
    ) -> Result<(), SliceError> {
        let instances = self.selected_instances(objects)?;
        if instances.len() < 3 || (distribute_type.is_z() && self.selected_auto_drop_on(&instances))
        {
            return Err(SliceError::InvalidInput(
                "distributing requires at least three selected instances".to_string(),
            ));
        }
        let axis = distribute_type.axis();
        // The per-instance axis coordinate is the bbox center
        // (`obj.center`, `get_selected_objects_info` `:594-619`),
        // collected before any move (`:498-506`), so later moves cannot
        // perturb the sort or the targets.
        let mut entries: Vec<((usize, usize), f64)> = Vec::with_capacity(instances.len());
        for &key in &instances {
            let (min, max) = selection::instance_bounding_box(&self.project, key);
            entries.push((key, (min[axis] + max[axis]) * 0.5));
        }
        // Upstream sorts with unstable `std::sort` (`:508-511`), so tied
        // centers have unspecified relative order there; this stable
        // `total_cmp` sort keeps selection order for ties.
        entries.sort_by(|a, b| a.1.total_cmp(&b.1));
        let min_coord = entries[0].1;
        let max_coord = entries[entries.len() - 1].1;
        let total_distance = max_coord - min_coord;
        let interval = total_distance / (entries.len() - 1) as f64;
        for (i, &(key, coord)) in entries.iter().enumerate().skip(1).take(entries.len() - 2) {
            let target_coord = min_coord + i as f64 * interval;
            let offset = target_coord - coord;
            if offset.abs() > MIN_DISPLACEMENT {
                let mut displacement = [0.0; 3];
                displacement[axis] = offset;
                selection::translate(&mut self.project, key, displacement);
                self.plates
                    .notify_instance_update(&Model(&mut self.project), key);
            }
        }
        Ok(())
    }
}

/// The ported `DISTRIBUTE_X` / `DISTRIBUTE_Y` / `DISTRIBUTE_Z` values
/// of the upstream `GLGizmoAlignment::AlignType` (menu items at
/// `GUI_Factories.cpp:2445`, `:2446` and `:2447`, dispatch
/// `distribute_objects`, `GLGizmoAlignment.cpp:78-94`): `distribute_x`
/// (`:258-266`) reads `obj.center.x()`, `distribute_y` (`:249-257`)
/// reads `obj.center.y()`, `distribute_z` (`:267-274`) reads
/// `obj.center.z()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DistributeType {
    /// Distribute left-right (X): equally spaced bbox centers on X.
    X,
    /// Distribute front-back (Y): equally spaced bbox centers on Y.
    Y,
    /// Distribute top-bottom (Z): equally spaced bbox centers on Z.
    Z,
}

impl DistributeType {
    /// The distribution axis (`obj.center.x()` for X, `obj.center.y()`
    /// for Y, `obj.center.z()` for Z in `distribute_x` / `distribute_y` /
    /// `distribute_z`).
    fn axis(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// Whether the type is the Z distribute (`DISTRIBUTE_Z`): the `is_z`
    /// type of `get_items_count` (`GLGizmoAlignment.cpp:737-738`) that
    /// carries the Auto-Drop condition (`:749-750`).
    fn is_z(self) -> bool {
        matches!(self, Self::Z)
    }
}
