//! `Plater::on_config_change` (`Plater.cpp:21636-21810`) for a live session: compose the selected
//! presets/drafts once and take over settings, bed, plate size/origins and default towers without
//! reloading the model or dropping edits, painting, purge mode or undo history.

use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{ProfileRequest, SliceError};

use super::super::plate_list::BedChange;
use super::PlaterSession;

/// The keys `Plater::priv::set_bed_shape` reads (`Plater.cpp:15040-15091`, `on_config_change`).
/// Plater.cpp:21697-21714,21742-21746 (`on_config_change` sets `bed_shape_changed`).
const BED_KEYS: &[&str] = &[
    "printable_area",
    "bed_exclude_volume_mode",
    "bed_exclude_area",
    "bed_exclude_volumes",
    "extruder_bed_exclude_volumes",
    "extruder_offset",
    "bed_custom_texture",
    "bed_custom_model",
    "extruder_clearance_height_to_lid",
    "extruder_clearance_height_to_rod",
    "printable_height",
    "printer_model",
];

/// Plater.cpp:21726-21730 (`belt_edge_changed`): re-check instances, no bed change.
const BELT_KEYS: &[&str] = &[
    "belt_printer",
    "belt_printer_infinite_y",
    "belt_slice_rotation",
    "belt_slice_rotation_angle",
];

impl PlaterSession {
    /// `on_config_change`: composes the selected presets including drafts once, replaces the
    /// project settings, and updates plates only when a bed key changed. Returns whether the bed
    /// changed.
    pub fn apply_config_change<'a>(
        &mut self,
        request: impl ProfileRequest<'a>,
    ) -> Result<bool, SliceError> {
        let (raw, settings) = self.with_profile_project(request, |project| {
            Ok((
                project.documents().project_settings_raw.clone(),
                project.settings().clone(),
            ))
        })?;
        let old_config = DynamicPrintConfig::new(self.project.settings())?;
        let new_config = DynamicPrintConfig::new(&settings)?;
        let bed_changed = BED_KEYS
            .iter()
            .any(|key| old_config.token(key) != new_config.token(key));
        let belt_changed = BELT_KEYS
            .iter()
            .any(|key| old_config.token(key) != new_config.token(key));
        self.project.replace_composed_settings(raw, settings);
        let config = DynamicPrintConfig::new(self.project.settings())?;
        if !bed_changed {
            if belt_changed {
                self.plates.recheck_belt_edge(&self.project, &config)?;
            }
            return Ok(false);
        }
        let size = crate::project::plate_dimensions(self.project.settings());
        let height = self.project.settings().printer.remaining.printable_height.0 as i32;
        let shape = crate::project::plate_bounds::shape(self.project.settings());
        let (_, size_changed) = self.plates.apply_bed_change(
            BedChange {
                size,
                height,
                shape,
            },
            &mut self.project,
            &config,
        )?;
        if size_changed {
            let mut positions = self.tower_positions();
            if positions.0.is_empty() {
                positions.0.push(0.0);
            }
            if positions.1.is_empty() {
                positions.1.push(0.0);
            }
            self.place_new_towers(&config, &mut positions, 0)?;
            self.wipe_tower = Some(positions);
        }
        Ok(true)
    }
}
