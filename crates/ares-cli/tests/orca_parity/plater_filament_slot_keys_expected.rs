// Original 2.5.0 window saves (gui-probe) for the nullable filament keys after slot edits.

const ADDED: &[(&str, &[&str])] = &[
    ("filament_adaptive_volumetric_speed", &["0", "0", "0"]),
    ("filament_cooling_before_tower", &["10", "10", "10"]),
    ("filament_deretraction_speed", &["nil", "nil", "nil"]),
    ("filament_flow_ratio", &["0.98", "0.98", "0.98"]),
    ("filament_flush_temp", &["0", "0", "0"]),
    ("filament_flush_temp_fast", &["0", "0", "0"]),
    ("filament_flush_volumetric_speed", &["0", "0", "0"]),
    ("filament_ironing_flow", &["nil", "nil", "nil"]),
    ("filament_ironing_inset", &["nil", "nil", "nil"]),
    ("filament_ironing_spacing", &["nil", "nil", "nil"]),
    ("filament_ironing_speed", &["nil", "nil", "nil"]),
    ("filament_long_retractions_when_cut", &["nil", "nil", "nil"]),
    ("filament_pre_cooling_temperature", &["0", "0", "0"]),
    ("filament_pre_cooling_temperature_nc", &["0", "0", "0"]),
    ("filament_preheat_temperature_delta", &["0", "0", "0"]),
    ("filament_ramming_travel_time", &["0", "0", "0"]),
    ("filament_ramming_travel_time_nc", &["0", "0", "0"]),
    ("filament_ramming_volumetric_speed", &["-1", "-1", "-1"]),
    ("filament_ramming_volumetric_speed_nc", &["-1", "-1", "-1"]),
    ("filament_retract_after_wipe", &["nil", "nil", "nil"]),
    ("filament_retract_before_wipe", &["nil", "nil", "nil"]),
    ("filament_retract_length_nc", &["10", "10", "10"]),
    ("filament_retract_length_toolchange", &["nil", "nil", "nil"]),
    ("filament_retract_lift_above", &["nil", "nil", "nil"]),
    ("filament_retract_lift_below", &["nil", "nil", "nil"]),
    ("filament_retract_lift_enforce", &["nil", "nil", "nil"]),
    ("filament_retract_restart_extra", &["nil", "nil", "nil"]),
    (
        "filament_retract_restart_extra_toolchange",
        &["nil", "nil", "nil"],
    ),
    (
        "filament_retract_when_changing_layer",
        &["nil", "nil", "nil"],
    ),
    (
        "filament_retraction_distances_when_cut",
        &["nil", "nil", "nil"],
    ),
    ("filament_retraction_length", &["nil", "nil", "nil"]),
    ("filament_retraction_minimum_travel", &["nil", "nil", "nil"]),
    ("filament_retraction_speed", &["nil", "nil", "nil"]),
    ("filament_wipe", &["nil", "nil", "nil"]),
    ("filament_wipe_distance", &["nil", "nil", "nil"]),
    ("filament_z_hop", &["nil", "nil", "nil"]),
    ("filament_z_hop_types", &["nil", "nil", "nil"]),
    ("long_retractions_when_ec", &["0", "0", "0"]),
    ("retraction_distances_when_ec", &["10", "10", "10"]),
];

const DELETED: &[(&str, &[&str])] = &[
    ("filament_adaptive_volumetric_speed", &["0"]),
    ("filament_cooling_before_tower", &["10"]),
    ("filament_deretraction_speed", &["nil"]),
    ("filament_flow_ratio", &["0.98"]),
    ("filament_flush_temp", &["0"]),
    ("filament_flush_temp_fast", &["0"]),
    ("filament_flush_volumetric_speed", &["0"]),
    ("filament_ironing_flow", &["nil"]),
    ("filament_ironing_inset", &["nil"]),
    ("filament_ironing_spacing", &["nil"]),
    ("filament_ironing_speed", &["nil"]),
    ("filament_long_retractions_when_cut", &["nil"]),
    ("filament_pre_cooling_temperature", &["0"]),
    ("filament_pre_cooling_temperature_nc", &["0"]),
    ("filament_preheat_temperature_delta", &["0"]),
    ("filament_ramming_travel_time", &["0"]),
    ("filament_ramming_travel_time_nc", &["0"]),
    ("filament_ramming_volumetric_speed", &["-1"]),
    ("filament_ramming_volumetric_speed_nc", &["-1"]),
    ("filament_retract_after_wipe", &["nil"]),
    ("filament_retract_before_wipe", &["nil"]),
    ("filament_retract_length_nc", &["10"]),
    ("filament_retract_length_toolchange", &["nil"]),
    ("filament_retract_lift_above", &["nil"]),
    ("filament_retract_lift_below", &["nil"]),
    ("filament_retract_lift_enforce", &["nil"]),
    ("filament_retract_restart_extra", &["nil"]),
    ("filament_retract_restart_extra_toolchange", &["nil"]),
    ("filament_retract_when_changing_layer", &["nil"]),
    ("filament_retraction_distances_when_cut", &["nil"]),
    ("filament_retraction_length", &["nil"]),
    ("filament_retraction_minimum_travel", &["nil"]),
    ("filament_retraction_speed", &["nil"]),
    ("filament_wipe", &["nil"]),
    ("filament_wipe_distance", &["nil"]),
    ("filament_z_hop", &["nil"]),
    ("filament_z_hop_types", &["nil"]),
    ("long_retractions_when_ec", &["0"]),
    ("retraction_distances_when_ec", &["10"]),
];

const CHANGED: &[(&str, &[&str])] = &[
    (
        "filament_adaptive_volumetric_speed",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_cooling_before_tower",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_deretraction_speed",
        &["nil", "nil", "40", "nil", "40", "nil", "40"],
    ),
    (
        "filament_flow_ratio",
        &["0.98", "0.98", "0.985", "0.98", "0.985", "0.98", "0.985"],
    ),
    ("filament_flush_temp", &["0", "0", "0", "0", "0", "0", "0"]),
    ("filament_flush_temp_fast", &["0", "0", "0", "0"]),
    (
        "filament_flush_volumetric_speed",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_ironing_flow",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_ironing_inset",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_ironing_spacing",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_ironing_speed",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_long_retractions_when_cut",
        &["nil", "1", "1", "1", "1", "1", "1"],
    ),
    (
        "filament_pre_cooling_temperature",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_pre_cooling_temperature_nc",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_preheat_temperature_delta",
        &["0", "10", "10", "10", "10", "10", "10"],
    ),
    (
        "filament_ramming_travel_time",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_ramming_travel_time_nc",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_ramming_volumetric_speed",
        &["-1", "-1", "-1", "-1", "-1", "-1", "-1"],
    ),
    (
        "filament_ramming_volumetric_speed_nc",
        &["-1", "-1", "-1", "-1", "-1", "-1", "-1"],
    ),
    (
        "filament_retract_after_wipe",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_before_wipe",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_length_nc",
        &["14", "14", "14", "14", "14", "14", "14"],
    ),
    (
        "filament_retract_length_toolchange",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_lift_above",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_lift_below",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_lift_enforce",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_restart_extra",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_restart_extra_toolchange",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_when_changing_layer",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retraction_distances_when_cut",
        &["nil", "18", "18", "18", "18", "18", "18"],
    ),
    (
        "filament_retraction_length",
        &["nil", "nil", "0.4", "nil", "0.4", "nil", "0.4"],
    ),
    (
        "filament_retraction_minimum_travel",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retraction_speed",
        &["nil", "nil", "40", "nil", "40", "nil", "40"],
    ),
    (
        "filament_wipe",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_wipe_distance",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_z_hop",
        &["nil", "nil", "0.6", "nil", "0.6", "nil", "0.6"],
    ),
    (
        "filament_z_hop_types",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "long_retractions_when_ec",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "retraction_distances_when_ec",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
];
