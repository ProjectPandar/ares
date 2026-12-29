const EXTRUDER_OPTION_KEYS: &[&str] = &[
    "extruder_type",
    "nozzle_diameter",
    "default_nozzle_volume_type",
    "min_layer_height",
    "max_layer_height",
    "extruder_offset",
    "extruder_printable_height",
    "nozzle_volume",
    "nozzle_type",
    "nozzle_flush_dataset",
    "retraction_length",
    "z_hop",
    "z_hop_types",
    "travel_slope",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "retraction_speed",
    "deretraction_speed",
    "retract_after_wipe",
    "retract_before_wipe",
    "retract_restart_extra",
    "retraction_minimum_travel",
    "wipe",
    "wipe_distance",
    "retract_when_changing_layer",
    "retract_length_toolchange",
    "retract_restart_extra_toolchange",
    "extruder_colour",
    "default_filament_profile",
    "retraction_distances_when_cut",
    "long_retractions_when_cut",
];

const EXTRUDER_RETRACT_KEYS: &[&str] = &[
    "deretraction_speed",
    "long_retractions_when_cut",
    "retract_after_wipe",
    "retract_before_wipe",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "retract_restart_extra",
    "retract_when_changing_layer",
    "retraction_distances_when_cut",
    "retraction_length",
    "retraction_minimum_travel",
    "retraction_speed",
    "travel_slope",
    "wipe",
    "wipe_distance",
    "z_hop",
    "z_hop_types",
];

const FILAMENT_OPTION_KEYS: &[&str] = &[
    "filament_diameter",
    "min_layer_height",
    "max_layer_height",
    "volumetric_speed_coefficients",
    "retraction_length",
    "z_hop",
    "z_hop_types",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "retraction_speed",
    "deretraction_speed",
    "retract_after_wipe",
    "retract_before_wipe",
    "retract_restart_extra",
    "retraction_minimum_travel",
    "wipe",
    "wipe_distance",
    "retract_when_changing_layer",
    "retract_length_toolchange",
    "retract_restart_extra_toolchange",
    "filament_colour",
    "default_filament_profile",
    "retraction_distances_when_cut",
    "long_retractions_when_cut",
];

const FILAMENT_RETRACT_KEYS: &[&str] = &[
    "deretraction_speed",
    "long_retractions_when_cut",
    "retract_after_wipe",
    "retract_before_wipe",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "retract_restart_extra",
    "retract_when_changing_layer",
    "retraction_distances_when_cut",
    "retraction_length",
    "retraction_minimum_travel",
    "retraction_speed",
    "wipe",
    "wipe_distance",
    "z_hop",
    "z_hop_types",
];

// PrintConfig.cpp:10102–10148: the same key authority as the typed apply adapter.
const PRINT_OPTIONS_WITH_VARIANT_KEYS: &[&str] = &[
    "bridge_acceleration",
    "bridge_speed",
    "default_acceleration",
    "default_jerk",
    "default_junction_deviation",
    "enable_overhang_speed",
    "gap_infill_speed",
    "infill_jerk",
    "initial_layer_acceleration",
    "initial_layer_infill_speed",
    "initial_layer_jerk",
    "initial_layer_speed",
    "initial_layer_travel_acceleration",
    "initial_layer_travel_jerk",
    "initial_layer_travel_speed",
    "inner_wall_acceleration",
    "inner_wall_jerk",
    "inner_wall_speed",
    "internal_bridge_speed",
    "internal_solid_infill_acceleration",
    "internal_solid_infill_speed",
    "outer_wall_acceleration",
    "outer_wall_jerk",
    "outer_wall_speed",
    "overhang_1_4_speed",
    "overhang_2_4_speed",
    "overhang_3_4_speed",
    "overhang_4_4_speed",
    "print_extruder_id",
    "print_extruder_variant",
    "slowdown_for_curled_perimeters",
    "small_perimeter_speed",
    "small_perimeter_threshold",
    "small_support_perimeter_speed",
    "small_support_perimeter_threshold",
    "sparse_infill_acceleration",
    "sparse_infill_speed",
    "support_interface_speed",
    "support_speed",
    "top_solid_infill_flow_ratio",
    "top_surface_acceleration",
    "top_surface_jerk",
    "top_surface_speed",
    "travel_acceleration",
    "travel_jerk",
    "travel_speed",
    "travel_speed_z",
];

const FILAMENT_OPTIONS_WITH_VARIANT_KEYS: &[&str] = &[
    "activate_air_filtration",
    "activate_air_filtration_during_print",
    "activate_air_filtration_on_completion",
    "adaptive_pressure_advance",
    "adaptive_pressure_advance_bridges",
    "adaptive_pressure_advance_model",
    "adaptive_pressure_advance_overhangs",
    "additional_cooling_fan_speed",
    "complete_print_exhaust_fan_speed",
    "during_print_exhaust_fan_speed",
    "enable_pressure_advance",
    "fan_max_speed",
    "fan_min_speed",
    "filament_adaptive_volumetric_speed",
    "filament_cooling_before_tower",
    "filament_deretraction_speed",
    "filament_extruder_variant",
    "filament_flow_ratio",
    "filament_flush_temp",
    "filament_flush_volumetric_speed",
    "filament_ironing_flow",
    "filament_ironing_inset",
    "filament_ironing_spacing",
    "filament_ironing_speed",
    "filament_long_retractions_when_cut",
    "filament_max_volumetric_speed",
    "filament_minimal_purge_on_wipe_tower",
    "filament_multitool_ramming",
    "filament_multitool_ramming_flow",
    "filament_multitool_ramming_volume",
    "filament_pre_cooling_temperature",
    "filament_pre_cooling_temperature_nc",
    "filament_preheat_temperature_delta",
    "filament_ramming_travel_time",
    "filament_ramming_travel_time_nc",
    "filament_ramming_volumetric_speed",
    "filament_ramming_volumetric_speed_nc",
    "filament_retract_after_wipe",
    "filament_retract_before_wipe",
    "filament_retract_length_nc",
    "filament_retract_length_toolchange",
    "filament_retract_lift_above",
    "filament_retract_lift_below",
    "filament_retract_lift_enforce",
    "filament_retract_restart_extra",
    "filament_retract_restart_extra_toolchange",
    "filament_retract_when_changing_layer",
    "filament_retraction_distances_when_cut",
    "filament_retraction_length",
    "filament_retraction_minimum_travel",
    "filament_retraction_speed",
    "filament_wipe",
    "filament_wipe_distance",
    "filament_z_hop",
    "filament_z_hop_types",
    "long_retractions_when_ec",
    "nozzle_temperature",
    "nozzle_temperature_initial_layer",
    "nozzle_temperature_range_high",
    "nozzle_temperature_range_low",
    "pressure_advance",
    "retraction_distances_when_ec",
    "volumetric_speed_coefficients",
];

const PRINTER_EXTRUDER_OPTION_KEYS: &[&str] = &[
    "default_nozzle_volume_type",
    "extruder_printable_area",
    "extruder_printable_height",
    "extruder_type",
    "max_layer_height",
    "min_layer_height",
    "nozzle_diameter",
];

const PRINTER_OPTIONS_WITH_VARIANT_1_KEYS: &[&str] = &[
    "deretraction_speed",
    "hotend_cooling_rate",
    "hotend_heating_rate",
    "long_retractions_when_cut",
    "nozzle_flush_dataset",
    "nozzle_type",
    "nozzle_volume",
    "printer_extruder_id",
    "printer_extruder_variant",
    "retract_after_wipe",
    "retract_before_wipe",
    "retract_length_toolchange",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "retract_restart_extra",
    "retract_restart_extra_toolchange",
    "retract_when_changing_layer",
    "retraction_distances_when_cut",
    "retraction_length",
    "retraction_minimum_travel",
    "retraction_speed",
    "travel_slope",
    "wipe",
    "wipe_distance",
    "z_hop",
    "z_hop_types",
];

const PRINTER_OPTIONS_WITH_VARIANT_2_KEYS: &[&str] = &[
    "machine_max_acceleration_e",
    "machine_max_acceleration_extruding",
    "machine_max_acceleration_retracting",
    "machine_max_acceleration_travel",
    "machine_max_acceleration_x",
    "machine_max_acceleration_y",
    "machine_max_acceleration_z",
    "machine_max_jerk_e",
    "machine_max_jerk_x",
    "machine_max_jerk_y",
    "machine_max_jerk_z",
    "machine_max_junction_deviation",
    "machine_max_speed_e",
    "machine_max_speed_x",
    "machine_max_speed_y",
    "machine_max_speed_z",
];

pub const fn extruder_option_keys() -> &'static [&'static str] {
    EXTRUDER_OPTION_KEYS
}

pub const fn extruder_retract_keys() -> &'static [&'static str] {
    EXTRUDER_RETRACT_KEYS
}

pub const fn filament_option_keys() -> &'static [&'static str] {
    FILAMENT_OPTION_KEYS
}

pub const fn filament_retract_keys() -> &'static [&'static str] {
    FILAMENT_RETRACT_KEYS
}

pub const fn print_options_with_variant() -> &'static [&'static str] {
    PRINT_OPTIONS_WITH_VARIANT_KEYS
}

pub const fn filament_options_with_variant() -> &'static [&'static str] {
    FILAMENT_OPTIONS_WITH_VARIANT_KEYS
}

pub const fn printer_extruder_options() -> &'static [&'static str] {
    PRINTER_EXTRUDER_OPTION_KEYS
}

pub const fn printer_options_with_variant_1() -> &'static [&'static str] {
    PRINTER_OPTIONS_WITH_VARIANT_1_KEYS
}

pub const fn printer_options_with_variant_2() -> &'static [&'static str] {
    PRINTER_OPTIONS_WITH_VARIANT_2_KEYS
}
