//! The object menu's "Drop" (`Plater::drop_selection`,
//! `Plater.cpp:10936-10939` → `Selection::drop`, `Selection.cpp:575-595`).

use super::PlaterSession;
use super::selection;
use crate::{Point3d, SliceError};

/// `SINKING_Z_THRESHOLD` (`Model.hpp:1967`, a `float`): the menu item is
/// enabled only when `|min_z|` exceeds it (`Selection.cpp:570-573`).
const SINKING_Z_THRESHOLD: f64 = 0.001;

impl PlaterSession {
    /// Drops one object onto its plate: every instance shifts by
    /// `(0, 0, -min_z)`, where `min_z` is the lowest instance minimum over
    /// the object (`ModelObject::get_instance_min_z`, `Model.cpp:2491-2527`).
    /// Already on the bed is a no-op (the `can_drop` predicate). Unlike the
    /// gizmo follow-ups there is no `auto_drop` gate (`Selection::drop`
    /// itself has none), so a sinking object is lifted by the same vector.
    pub fn drop_object(&mut self, object: usize) -> Result<(), SliceError> {
        let instances = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .instances()
            .len();
        if instances == 0 {
            return Err(SliceError::InvalidInput(format!(
                "object {object} has no instances"
            )));
        }
        let min_z = (0..instances)
            .map(|instance| selection::instance_min_z(&self.project, (object, instance)))
            .fold(f64::MAX, f64::min);
        if min_z.abs() <= SINKING_Z_THRESHOLD {
            return Ok(());
        }
        for instance in 0..instances {
            let transform = self.project.objects()[object].instances()[instance].transform();
            self.project.set_instance_transform(
                object,
                instance,
                transform.pretranslated(Point3d::new(0.0, 0.0, -min_z)),
            );
        }
        Ok(())
    }
}
