//! What a changed bed does to the plates (`Plater::on_config_change`, `Plater.cpp:21636-21815`).

use super::PlateList;
use crate::plater::session::Model;
use crate::project::{plate_bounds, plate_dimensions};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, SliceError};

impl PlateList {
    /// `PartPlateList::reset_size` + `set_shapes` with the project's bed: new size, shape and origins,
    /// instances reassigned to the first plate they intersect, outside flags refreshed. Returns
    /// whether the plate size changed.
    pub(in crate::plater) fn apply_bed_change(
        &mut self,
        project: &mut Project,
        config: &DynamicPrintConfig,
    ) -> Result<bool, SliceError> {
        let settings = project.settings();
        let size = plate_dimensions(settings);
        let height = settings.printer.remaining.printable_height.0 as i32;
        let shape = plate_bounds::shape(settings);
        let size_changed = self.size != size || self.height != height;
        self.size = size;
        self.height = height;
        self.shape = shape;
        if size_changed {
            self.update_all_plates_pos(false, false, &mut Model(project));
            self.reload_all_objects(&Model(project));
        }
        self.recheck_outside(project, config)?;
        Ok(size_changed)
    }

    /// Re-checks every instance against its plate with the current bed shape and areas.
    pub(in crate::plater) fn recheck_outside(
        &mut self,
        project: &Project,
        config: &DynamicPrintConfig,
    ) -> Result<(), SliceError> {
        let zones = self.imex_zones(project, config);
        for index in 0..self.plates.len() {
            let keys: Vec<_> = self.plates[index].instances.iter().copied().collect();
            self.update_outside(index, keys, (project, config, &zones))?;
        }
        Ok(())
    }
}
