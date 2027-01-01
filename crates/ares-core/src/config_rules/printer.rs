//! `TabPrinter::toggle_options` (`Tab.cpp:6758-7125`): visible/enabled rules of
//! the printer settings window, in source order.

use crate::config_rules::{
    ConfigRuleCall, ConfigRuleCallKind, ConfigRuleChange, ConfigRuleFacts, ConfigRuleOutcome,
};
use crate::project_slice::gcode_emit::wipe_tower::estimate::config::ConfigValue;
use crate::{DynamicPrintConfig, GCodeFlavor, OptionMode};

fn text_at(config: &DynamicPrintConfig, key: &str, index: usize) -> String {
    match config.option(key) {
        ConfigValue::Enum(value) => value,
        ConfigValue::Text(value) if value.starts_with('[') => {
            serde_json::from_str::<Vec<String>>(&value)
                .ok()
                .and_then(|values| values.get(index).or_else(|| values.first()).cloned())
                .unwrap_or(value)
        }
        ConfigValue::Text(value) => value,
        ConfigValue::Strings(values) => values
            .get(index)
            .or_else(|| values.first())
            .cloned()
            .unwrap_or_default(),
        other => panic!("{key} is not text: {other:?}"),
    }
}

fn bool_at(config: &DynamicPrintConfig, key: &str, index: usize) -> bool {
    match config.option(key) {
        ConfigValue::Bool(value) => value,
        ConfigValue::Bools(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(false),
        other => panic!("{key} is not bool: {other:?}"),
    }
}

fn float_at(config: &DynamicPrintConfig, key: &str, index: usize) -> f64 {
    match config.option(key) {
        ConfigValue::Float(value) => value,
        ConfigValue::Int(value) => value as f64,
        ConfigValue::Floats(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(0.0),
        ConfigValue::Ints(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(0) as f64,
        other => panic!("{key} is not float: {other:?}"),
    }
}

fn int_at(config: &DynamicPrintConfig, key: &str, index: usize) -> i64 {
    match config.option(key) {
        ConfigValue::Int(value) => value,
        ConfigValue::Ints(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(0),
        other => panic!("{key} is not int: {other:?}"),
    }
}

fn floats(config: &DynamicPrintConfig, key: &str) -> Vec<f64> {
    match config.option(key) {
        ConfigValue::Floats(values) => values,
        ConfigValue::Ints(values) => values.into_iter().map(|value| value as f64).collect(),
        other => panic!("{key} is not a float vector: {other:?}"),
    }
}

pub fn printer_toggle_options(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    let mut calls = Vec::new();
    let mut push = |kind: ConfigRuleCallKind,
                    key: &'static str,
                    enabled: bool,
                    index: i32,
                    reason: &'static str,
                    values: Vec<String>| {
        calls.push(ConfigRuleCall {
            key,
            kind,
            enabled: Some(enabled),
            index,
            reason,
            label: "",
            checked: false,
            values,
        });
    };

    let flavor_text = text_at(config, "gcode_flavor", 0);
    let flavor: GCodeFlavor =
        serde_json::from_value(serde_json::Value::String(flavor_text)).unwrap_or_default();
    let is_bbl = facts.is_bbl_printer;
    let is_belt = bool_at(config, "belt_printer", 0);
    let expert = matches!(facts.mode, OptionMode::Expert | OptionMode::Develop);
    let rot_axis_none = text_at(config, "belt_slice_rotation", 0) == "none";
    let support_parallel_printheads = bool_at(config, "support_parallel_printheads", 0);
    let extruder_count = match config.option("nozzle_diameter") {
        ConfigValue::Floats(values) => values.len(),
        _ => 1,
    }
    .max(1);
    let bed_exclude_volume_mode = text_at(config, "bed_exclude_volume_mode", 0);
    let per_extruder_exclusions = bed_exclude_volume_mode == "per_extruder";
    let support_cooling_filter = bool_at(config, "support_cooling_filter", 0);
    let auxiliary_fan = bool_at(config, "auxiliary_fan", 0);
    let wrapping_detection = facts.printer.support_wrapping_detection;
    let wipe_tower_type = text_at(config, "wipe_tower_type", 0);
    let supports_wipe_tower_2 = !is_bbl && wipe_tower_type == "type2";
    let semm = bool_at(config, "single_extruder_multi_material", 0);
    let is_imex = bool_at(config, "is_imex", 0);
    let use_firmware_retraction = bool_at(config, "use_firmware_retraction", 0);
    let variant = facts.variant_index.max(0) as usize;
    let have_retract_length = float_at(config, "retraction_length", variant) > 0.0;
    let retraction = have_retract_length || use_firmware_retraction;
    let z_hop = float_at(config, "z_hop", variant);
    let wipe = bool_at(config, "wipe", variant);
    let retract_before_wipe = float_at(config, "retract_before_wipe", variant);
    let retract_after_wipe = float_at(config, "retract_after_wipe", variant);
    let toolchange_retraction = float_at(config, "retract_length_toolchange", variant) > 0.0;
    let long_retractions_when_cut = bool_at(config, "long_retractions_when_cut", variant);
    let enable_long_retraction_when_cut = int_at(config, "enable_long_retraction_when_cut", 0) != 0;
    let z_hop_type = text_at(config, "z_hop_types", variant);
    let marlin_legacy = flavor == GCodeFlavor::MarlinLegacy;
    let marlin_firmware = flavor == GCodeFlavor::MarlinFirmware;
    let klipper = flavor == GCodeFlavor::Klipper;
    let reprap_firmware = flavor == GCodeFlavor::RepRapFirmware;
    let junction_deviation = floats(config, "machine_max_junction_deviation");
    let enable_jerk = !marlin_firmware || junction_deviation.iter().all(|value| *value == 0.0);
    let emit_machine_limits_to_gcode = bool_at(config, "emit_machine_limits_to_gcode", 0);
    let resonance_avoidance = bool_at(config, "resonance_avoidance", 0);
    let input_shaping_compatible = marlin_firmware || reprap_firmware;
    let input_shaping_emit = bool_at(config, "input_shaping_emit", 0);
    let input_shaping_enabled =
        input_shaping_compatible && emit_machine_limits_to_gcode && input_shaping_emit;
    let shaper_values = crate::input_shaper_type_names(flavor, true);
    let mut changes = Vec::new();
    let current_shaper = text_at(config, "input_shaping_type", 0);
    if !shaper_values.contains(&current_shaper)
        && let Some(first) = shaper_values.first()
        && config
            .set_deserialize_strict("input_shaping_type", first)
            .is_ok()
    {
        changes.push(ConfigRuleChange {
            key: "input_shaping_type",
            value: first.clone(),
        });
    }

    // Basic information
    let bbl_only = "This setting requires a Bambu Lab printer.";
    for key in ["scan_first_layer", "bbl_use_printhost"] {
        push(
            ConfigRuleCallKind::Line,
            key,
            is_bbl,
            -1,
            bbl_only,
            Vec::new(),
        );
    }
    let non_bbl = "This setting is unavailable for Bambu Lab printers.";
    for key in [
        "use_firmware_retraction",
        "use_relative_e_distances",
        "support_multi_bed_types",
        "pellet_modded_printer",
        "bed_mesh_max",
        "bed_mesh_min",
        "bed_mesh_probe_distance",
        "adaptive_bed_mesh_margin",
        "thumbnails",
    ] {
        push(
            ConfigRuleCallKind::Line,
            key,
            !is_bbl,
            -1,
            non_bbl,
            Vec::new(),
        );
    }
    push(
        ConfigRuleCallKind::Line,
        "enable_power_loss_recovery",
        is_bbl || marlin_firmware,
        -1,
        "Power loss recovery requires a Bambu Lab printer or the Marlin firmware G-code flavor.",
        Vec::new(),
    );
    let tilt_reason = "Build plate tilt is derived from the belt tilt on belt printers.";
    push(
        ConfigRuleCallKind::Field,
        "build_plate_tilt_x",
        !is_belt,
        -1,
        tilt_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "build_plate_tilt_y",
        !is_belt,
        -1,
        tilt_reason,
        Vec::new(),
    );
    let belt_reason = "Enable belt printer mode to use this setting.";
    for key in [
        "belt_printer_infinite_y",
        "belt_slice_rotation_angle",
        "belt_slice_rotation",
    ] {
        push(
            ConfigRuleCallKind::Line,
            key,
            is_belt,
            -1,
            belt_reason,
            Vec::new(),
        );
    }
    for key in ["gcode_remap_x", "gcode_remap_y", "gcode_remap_z"] {
        push(
            ConfigRuleCallKind::Line,
            key,
            is_belt,
            -1,
            belt_reason,
            Vec::new(),
        );
    }
    push(
        ConfigRuleCallKind::Field,
        "belt_slice_rotation_angle",
        is_belt && !rot_axis_none,
        -1,
        "Enable belt printer mode and select a belt rotation axis to edit its angle.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "belt_frame_tilt_decouple",
        is_belt && expert,
        -1,
        "Enable belt printer mode and select Expert or Developer settings visibility to use this setting.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "belt_frame_tilt_angle",
        is_belt && expert && bool_at(config, "belt_frame_tilt_decouple", 0),
        -1,
        "Enable belt printer mode, select Expert or Developer settings visibility, and decouple the machine frame tilt to edit its angle.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "belt_support_floor_offset",
        is_belt,
        -1,
        belt_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "parallel_printheads_count",
        support_parallel_printheads,
        -1,
        "Enable support for parallel printheads to edit their count.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "bed_exclude_area",
        true,
        -1,
        "",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "bed_exclude_volume_mode",
        extruder_count > 1,
        -1,
        "Collision volume mode selection requires multiple extruders.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "bed_exclude_volumes",
        extruder_count <= 1 || !per_extruder_exclusions,
        -1,
        "Select a shared collision volume mode or use a single-extruder printer to edit this setting.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "fan_direction",
        auxiliary_fan,
        -1,
        "Enable the auxiliary fan to edit its direction.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "support_air_filtration",
        !support_cooling_filter,
        -1,
        "Air filtration and the cooling filter are alternative accessories; disable cooling filter support to use air filtration.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "cooling_filter_enabled",
        support_cooling_filter,
        -1,
        "Enable cooling filter support in the printer profile to use this setting.",
        Vec::new(),
    );

    // Machine G-code
    push(
        ConfigRuleCallKind::Line,
        "wrapping_detection_gcode",
        wrapping_detection,
        -1,
        "The selected printer does not support wrapping detection.",
        Vec::new(),
    );

    // Multimaterial
    push(
        ConfigRuleCallKind::Line,
        "enable_belt_purge_tower",
        is_belt,
        -1,
        "Enable belt printer mode to use the belt purge tower.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "wipe_tower_type",
        !is_bbl && !is_belt,
        -1,
        "Wipe tower type selection is unavailable for Bambu Lab printers and belt printers.",
        Vec::new(),
    );
    let wipe2_reason = "Select wipe tower Type 2 on a non-Bambu printer to use this setting.";
    for key in [
        "enable_filament_ramming",
        "cooling_tube_retraction",
        "cooling_tube_length",
        "parking_pos_retraction",
        "extra_loading_move",
        "high_current_on_filament_swap",
    ] {
        push(
            ConfigRuleCallKind::Field,
            key,
            supports_wipe_tower_2,
            -1,
            wipe2_reason,
            Vec::new(),
        );
    }
    push(
        ConfigRuleCallKind::Field,
        "extruders_count",
        !semm,
        -1,
        "Extruder count cannot be edited in single extruder multimaterial mode.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "manual_filament_change",
        semm,
        -1,
        "Enable single extruder multimaterial mode to use manual filament changes.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "purge_in_prime_tower",
        semm && supports_wipe_tower_2,
        -1,
        "Enable single extruder multimaterial mode with wipe tower Type 2 on a non-Bambu printer to use this setting.",
        Vec::new(),
    );
    let imex_reason = "Enable IDEX/IQEX printer mode to use this setting.";
    for key in [
        "imex_gantry_count",
        "imex_tools_per_gantry",
        "imex_nozzle_clearance_x",
        "imex_nozzle_clearance_y",
        "imex_carriage_margin",
        "imex_tool_layout",
        "imex_viz_theme",
        "imex_firmware_managed_zones",
    ] {
        push(
            ConfigRuleCallKind::Field,
            key,
            is_imex,
            -1,
            imex_reason,
            Vec::new(),
        );
    }
    let tower_change_reason = "Use multiple extruders with wipe tower Type 2 on a non-Bambu printer and disable single extruder multimaterial mode.";
    let tool_change = !semm && supports_wipe_tower_2 && extruder_count > 1;
    push(
        ConfigRuleCallKind::Field,
        "tool_change_on_wipe_tower",
        tool_change,
        -1,
        tower_change_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "wait_for_temp_on_wipe_tower",
        tool_change,
        -1,
        tower_change_reason,
        Vec::new(),
    );

    // Extruder
    let geometry_reason =
        "The extruder printable area and height are fixed by the printer profile.";
    let dual_reason = "This setting is shown for printers with exactly two extruders.";
    push(
        ConfigRuleCallKind::Field,
        "extruder_printable_area",
        false,
        0,
        geometry_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "extruder_printable_area",
        extruder_count == 2,
        0,
        dual_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "extruder_bed_exclude_volumes",
        extruder_count > 1 && per_extruder_exclusions,
        0,
        "Select per-extruder collision volumes on a printer with multiple extruders to edit this setting.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "extruder_printable_height",
        false,
        0,
        geometry_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "extruder_printable_height",
        extruder_count == 2,
        0,
        dual_reason,
        Vec::new(),
    );
    let retraction_reason =
        "Set retraction length above zero or enable firmware retraction to use this setting.";
    push(
        ConfigRuleCallKind::Field,
        "retraction_minimum_travel",
        retraction,
        0,
        retraction_reason,
        Vec::new(),
    );
    for key in ["z_hop", "retract_when_changing_layer"] {
        push(
            ConfigRuleCallKind::Field,
            key,
            retraction,
            0,
            retraction_reason,
            Vec::new(),
        );
    }
    let lift_reason = "Enable retraction and set Z hop above zero to use this setting.";
    for key in [
        "retract_lift_above",
        "retract_lift_below",
        "retract_lift_enforce",
    ] {
        push(
            ConfigRuleCallKind::Field,
            key,
            retraction && z_hop > 0.0,
            0,
            lift_reason,
            Vec::new(),
        );
    }
    let non_firmware_reason =
        "Set retraction length above zero and disable firmware retraction to edit this setting.";
    for key in [
        "retraction_speed",
        "deretraction_speed",
        "retract_before_wipe",
        "retract_after_wipe",
        "retract_restart_extra",
        "wipe_distance",
    ] {
        push(
            ConfigRuleCallKind::Field,
            key,
            retraction && !use_firmware_retraction,
            0,
            non_firmware_reason,
            Vec::new(),
        );
    }
    push(
        ConfigRuleCallKind::Field,
        "retract_before_wipe",
        wipe && (retract_after_wipe - 100.0).abs() >= crate::calibration::EPSILON,
        0,
        "Enable retraction and wiping, and set retract after wipe below 100% to edit retract before wipe.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "retract_after_wipe",
        wipe && (retract_before_wipe - 100.0).abs() >= crate::calibration::EPSILON,
        0,
        "Enable retraction and wiping, and set retract before wipe below 100% to edit retract after wipe.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "wipe_distance",
        wipe,
        0,
        "Enable retraction and wiping to edit wipe distance.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "retract_length_toolchange",
        true,
        0,
        "This setting requires multiple extruders.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "retract_restart_extra_toolchange",
        toolchange_retraction,
        0,
        "Use multiple extruders and set tool change retraction length above zero to edit this setting.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "long_retractions_when_cut",
        !use_firmware_retraction && enable_long_retraction_when_cut,
        0,
        "Disable firmware retraction and allow long retraction when cutting to use this setting.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Line,
        "retraction_distances_when_cut",
        long_retractions_when_cut,
        0,
        "Enable long retraction when cutting to edit the retraction distance.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "travel_slope",
        z_hop_type != "Normal Lift",
        0,
        "Select a Z hop type other than Normal to edit travel slope.",
        Vec::new(),
    );

    // Motion ability
    push(
        ConfigRuleCallKind::Field,
        "machine_max_acceleration_travel",
        !marlin_legacy && !klipper,
        0,
        "Travel acceleration limits are unavailable for the Marlin legacy and Klipper G-code flavors.",
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "machine_max_junction_deviation",
        marlin_firmware,
        0,
        "This setting requires the Marlin firmware G-code flavor.",
        Vec::new(),
    );
    let jerk_reason = "Jerk limits are unavailable while Marlin uses nonzero junction deviation.";
    for key in [
        "machine_max_jerk_x",
        "machine_max_jerk_y",
        "machine_max_jerk_z",
        "machine_max_jerk_e",
    ] {
        push(
            ConfigRuleCallKind::Field,
            key,
            enable_jerk,
            0,
            jerk_reason,
            Vec::new(),
        );
    }
    push(
        ConfigRuleCallKind::Field,
        "emit_machine_limits_to_gcode",
        marlin_legacy || marlin_firmware || reprap_firmware,
        -1,
        "Emitting machine limits requires the Marlin legacy, Marlin or RepRapFirmware G-code flavor.",
        Vec::new(),
    );
    let resonance_reason = "Enable resonance avoidance to edit its speed range.";
    push(
        ConfigRuleCallKind::Field,
        "min_resonance_avoidance_speed",
        resonance_avoidance,
        -1,
        resonance_reason,
        Vec::new(),
    );
    push(
        ConfigRuleCallKind::Field,
        "max_resonance_avoidance_speed",
        resonance_avoidance,
        -1,
        resonance_reason,
        Vec::new(),
    );
    let input_shaping_compatible_reason =
        "This input shaping setting requires the Marlin or RepRapFirmware G-code flavor.";
    for key in [
        "input_shaping_emit",
        "input_shaping_type",
        "input_shaping_freq_x",
        "input_shaping_freq_y",
        "input_shaping_damp_x",
        "input_shaping_damp_y",
    ] {
        push(
            ConfigRuleCallKind::Line,
            key,
            input_shaping_compatible,
            -1,
            input_shaping_compatible_reason,
            if key == "input_shaping_type" {
                shaper_values.clone()
            } else {
                Vec::new()
            },
        );
    }
    if input_shaping_compatible {
        push(
            ConfigRuleCallKind::Field,
            "input_shaping_emit",
            emit_machine_limits_to_gcode,
            -1,
            "Enable emitting machine limits to G-code to emit input shaping settings.",
            Vec::new(),
        );
        let input_shaping_reason =
            "Enable emitting machine limits and input shaping to G-code to edit this setting.";
        let input_shaping_y_reason = "Enable emitting machine limits and input shaping to G-code with the Marlin firmware G-code flavor to edit separate Y-axis values.";
        push(
            ConfigRuleCallKind::Field,
            "input_shaping_type",
            input_shaping_enabled,
            -1,
            input_shaping_reason,
            shaper_values.clone(),
        );
        push(
            ConfigRuleCallKind::Field,
            "input_shaping_freq_x",
            input_shaping_enabled,
            -1,
            input_shaping_reason,
            Vec::new(),
        );
        push(
            ConfigRuleCallKind::Field,
            "input_shaping_freq_y",
            input_shaping_enabled && !reprap_firmware,
            -1,
            input_shaping_y_reason,
            Vec::new(),
        );
        push(
            ConfigRuleCallKind::Field,
            "input_shaping_damp_x",
            input_shaping_enabled,
            -1,
            input_shaping_reason,
            Vec::new(),
        );
        push(
            ConfigRuleCallKind::Field,
            "input_shaping_damp_y",
            input_shaping_enabled && !reprap_firmware,
            -1,
            input_shaping_y_reason,
            Vec::new(),
        );
    }
    ConfigRuleOutcome { calls, changes }
}
