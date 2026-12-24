//! The distribute half of the Align/Distribute operations
//! (`distribute_objects`, `GLGizmoAlignment.cpp:78-94`, `:447-531`).

use super::super::PlaterSession;
use crate::SliceError;

impl PlaterSession {
    /// Distributes a whole-object selection equally along the type's axis:
    /// the selected instances expand to all copies and stay on world axes
    /// (`distribute_objects_generic` `:447-531`). The coordinate-aware copy
    /// entry point is [`distribute_instances`](Self::distribute_instances).
    pub fn distribute(
        &mut self,
        objects: &[usize],
        distribute_type: DistributeType,
    ) -> Result<(), SliceError> {
        let instances = self.selected_instances(objects)?;
        self.distribute_instances(&instances, distribute_type, crate::CoordinateType::World)
    }
}

/// The ported `DISTRIBUTE_X` / `DISTRIBUTE_Y` / `DISTRIBUTE_Z` values.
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
    /// The distribution axis.
    pub(super) fn axis(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// Whether the type is the Z distribute (`DISTRIBUTE_Z`), carrying the
    /// Auto-Drop condition of `get_items_count` (`GLGizmoAlignment.cpp:749-750`).
    pub(super) fn is_z(self) -> bool {
        matches!(self, Self::Z)
    }
}
