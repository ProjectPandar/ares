//! Exclusion-volume processor result defaults and export warning text (`GCode.cpp:3039-3056`).

use crate::gcode_processor::{EMoveType, GCodeProcessorResult};
use crate::{PrintWarning, SlicingNotificationType, WarningLevel};

impl Default for GCodeProcessorResult {
    fn default() -> Self {
        Self {
            gcode_check_result: Default::default(),
            filament_map: Vec::new(),
            filament_change_stats: Default::default(),
            settings_ids: Default::default(),
            bed_type: Default::default(),
            moves: Default::default(),
            path_conflict: None,
            spiral_vase_mode: false,
            custom_gcode_per_print_z: Vec::new(),
            custom_gcode_times: Vec::new(),
            print_statistics: Default::default(),
            initial_layer_time: 0.0,
            bed_temperature_too_high: false,
            nozzle_hrc_too_low: false,
            traditional_timelapse_unsupported: false,
            timelapse_warning_code: 0,
            extruder_colors: Vec::new(),
            filament_diameters: Vec::new(),
            filament_densities: Vec::new(),
            filament_costs: Vec::new(),
            belt_view_transform: None,
            plate_mass: Default::default(),
            object_masses: Vec::new(),
            body_masses: Vec::new(),
            support_masses: Vec::new(),
            limit_filament_maps: Vec::new(),
            belt_tilt_angle: 0.0,
            belt_z_origin: 0.0,
            exclusion_volume_path_checked: false,
            exclusion_volume_path_conflict: false,
            exclusion_volume_travel_conflict: false,
            exclusion_volume_extrusion_conflict: false,
            exclusion_volume_other_motion_conflict: false,
            exclusion_volume_conflict_gcode_id: 0,
            exclusion_volume_conflict_move_id: 0,
            exclusion_volume_conflict_move_type: EMoveType::Noop,
            exclusion_volume_conflict_extruder_id: -1,
            exclusion_volume_conflict_region_id: 0,
            exclusion_volume_conflict_used_unknown_z: false,
        }
    }
}

pub(in crate::project_slice::gcode_emit) fn export_warning(
    result: &GCodeProcessorResult,
) -> Option<PrintWarning> {
    if !result.exclusion_volume_path_conflict {
        return None;
    }
    let extruder_id = result.exclusion_volume_conflict_extruder_id;
    let mut message = if extruder_id >= 0 {
        format!(
            "A G-code move intersects a collision volume for extruder {}. This may cause a printer collision.",
            extruder_id + 1
        )
    } else {
        "A G-code move intersects a collision volume. This may cause a printer collision."
            .to_owned()
    };
    if result.exclusion_volume_conflict_used_unknown_z {
        message.push_str(&format!(
            "\nThe intersecting move is at G-code line {}. Its Z position is unknown after homing, so Orca checked it against every height.",
            result.exclusion_volume_conflict_gcode_id
        ));
    }
    Some(PrintWarning {
        level: WarningLevel::Critical,
        message_type: SlicingNotificationType::SlicingExclusionVolumeToolpath,
        message,
        link: None,
    })
}
