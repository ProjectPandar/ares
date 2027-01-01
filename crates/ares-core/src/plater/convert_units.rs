//! Object menu Transform ▸ Convert units (`Plater::convert_unit`, `Plater.cpp:19499-19529`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::ConversionType;

impl PlaterSession {
    /// Converts the selected objects (all their volumes) or the selected volume indexes.
    /// The loaded object is grounded like `load_model_objects` (`Plater.cpp:10339-10429`).
    pub fn convert_units(
        &mut self,
        objects: &[usize],
        volumes: &[usize],
        conversion: ConversionType,
    ) -> Result<bool, SliceError> {
        let mut selected = objects.to_vec();
        selected.sort_unstable();
        selected.dedup();
        let changed = self.project.convert_units(&selected, volumes, conversion)?;
        if changed {
            for &object in &selected {
                self.project.ensure_object_on_bed(object);
                self.finish_object_edit(object);
            }
        }
        Ok(changed)
    }
}
