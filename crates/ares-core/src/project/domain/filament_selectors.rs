//! GUI selector clamp (`PresetBundle.cpp:5799-5818`) over the typed and raw config.

use crate::OrcaInt;
use crate::options::{
    clamp_feature_filament_selector, clamp_physical_filament_selector, clamp_raw_filament_selectors,
};

impl super::super::Project {
    pub(crate) fn clamp_filament_selectors(&mut self) {
        let count = self.settings.filament.gcode.filament_colour.0.len();
        {
            let object = &mut self.settings.process.object;
            object.support_filament = OrcaInt(clamp_physical_filament_selector(
                object.support_filament.0,
                count,
            ));
            object.support_interface_filament = OrcaInt(clamp_physical_filament_selector(
                object.support_interface_filament.0,
                count,
            ));
        }
        {
            let print = &mut self.settings.process.print;
            print.wipe_tower_filament = OrcaInt(clamp_physical_filament_selector(
                print.wipe_tower_filament.0,
                count,
            ));
        }
        {
            let region = &mut self.settings.process.region;
            region.outer_wall_filament_id = OrcaInt(clamp_feature_filament_selector(
                region.outer_wall_filament_id.0,
                count,
            ));
            region.inner_wall_filament_id = OrcaInt(clamp_feature_filament_selector(
                region.inner_wall_filament_id.0,
                count,
            ));
            region.sparse_infill_filament_id = OrcaInt(clamp_feature_filament_selector(
                region.sparse_infill_filament_id.0,
                count,
            ));
            region.internal_solid_filament_id = OrcaInt(clamp_feature_filament_selector(
                region.internal_solid_filament_id.0,
                count,
            ));
            region.top_surface_filament_id = OrcaInt(clamp_feature_filament_selector(
                region.top_surface_filament_id.0,
                count,
            ));
            region.bottom_surface_filament_id = OrcaInt(clamp_feature_filament_selector(
                region.bottom_surface_filament_id.0,
                count,
            ));
        }
        clamp_raw_filament_selectors(&mut self.documents.project_settings_raw, count);
    }
}
