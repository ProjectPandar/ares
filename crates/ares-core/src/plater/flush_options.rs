//! Whether the object menu shows Flush Options (`MenuFactory::append_menu_items_flush_options`,
//! `GUI_Factories.cpp:1203-1216`).

use super::PlaterSession;
use super::selection::selection_bounding_box;
use crate::SliceError;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

impl PlaterSession {
    /// The menu shows for the object at `object` when the current plate contains the object's
    /// selection box and its filaments (`get_extruders()`, custom G-code not counted) hold more
    /// than one.
    pub fn shows_flush_options(&self, object: usize) -> Result<bool, SliceError> {
        let instances = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?
            .instances()
            .len();
        let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
        for instance in 0..instances {
            let (min, max) = selection_bounding_box(&self.project, (object, instance));
            for axis in 0..3 {
                bbox.0[axis] = bbox.0[axis].min(min[axis]);
                bbox.1[axis] = bbox.1[axis].max(max[axis]);
            }
        }
        // The plate grouping dialog's config: the imported project's, else the session's.
        let source = self
            .imported_model()
            .map_or(&self.project, |(model, _)| model);
        let config = DynamicPrintConfig::new(source.settings())?;
        // `PartPlate::belt_open_edge` (`PartPlate.cpp:5321-5333`).
        let open_edge = (!self.plates.is_command_line())
            .then(|| {
                crate::project_slice::bed_open_edge::infinite_axis_edge(
                    &source.settings().printer.remaining,
                )
            })
            .flatten();
        if !self.plates.contains(self.current_plate, &bbox, open_edge) {
            return Ok(false);
        }
        let zones = self.plates.imex_zones(&self.project, &config);
        let extruders = self.plates.plate_extruders(
            self.current_plate,
            (&self.project, &config, &zones),
            false,
        )?;
        // Sorted and unique: one differing from the first is a second filament.
        Ok(extruders.len() > 1)
    }
}
