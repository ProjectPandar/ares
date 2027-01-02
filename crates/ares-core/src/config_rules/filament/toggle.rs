use crate::config_rules::{ConfigRuleCall, ConfigRuleCallKind, ConfigRuleFacts, FilamentRulePage};
use crate::{DynamicPrintConfig, ProjectBedType, WipeTowerType};

use super::{overrides, value};

const BED_TEMP_KEYS: &[&str] = &[
    "supertack_plate_temp_initial_layer",
    "cool_plate_temp_initial_layer",
    "textured_cool_plate_temp_initial_layer",
    "eng_plate_temp_initial_layer",
    "textured_plate_temp_initial_layer",
    "hot_plate_temp_initial_layer",
];

fn field(
    calls: &mut Vec<ConfigRuleCall>,
    key: &'static str,
    enabled: bool,
    index: i32,
    reason: &'static str,
) {
    calls.push(ConfigRuleCall {
        key,
        kind: ConfigRuleCallKind::Field,
        enabled: Some(enabled),
        index,
        reason,
        label: "",
        checked: false,
        values: Vec::new(),
        page: "",
    });
}

fn line(
    calls: &mut Vec<ConfigRuleCall>,
    key: &'static str,
    enabled: bool,
    index: i32,
    reason: &'static str,
) {
    calls.push(ConfigRuleCall {
        key,
        kind: ConfigRuleCallKind::Line,
        enabled: Some(enabled),
        index,
        reason,
        label: "",
        checked: false,
        values: Vec::new(),
        page: "",
    });
}

fn cooling(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    calls: &mut Vec<ConfigRuleCall>,
) {
    let has_overhang_fan = value::bool_at(config, "enable_overhang_bridge_fan", 0);
    for key in [
        "overhang_fan_speed",
        "overhang_fan_threshold",
        "internal_bridge_fan_speed",
    ] {
        field(
            calls,
            key,
            has_overhang_fan,
            -1,
            "Enable cooling for overhangs and bridges to edit this setting.",
        );
    }
    let slow_down = value::bool_at(config, "slow_down_for_layer_cooling", 0);
    field(
        calls,
        "dont_slow_down_outer_wall",
        slow_down,
        -1,
        "Enable slowing down for layer cooling to use this setting.",
    );
    let close_fan = value::int_at(config, "close_fan_the_first_x_layers", 0);
    let initial_layer_enabled = close_fan <= 0;
    line(
        calls,
        "initial_layer_fan_speed",
        initial_layer_enabled,
        -1,
        "Set the number of initial layers without cooling to zero to override the first layer fan speed.",
    );
    if !initial_layer_enabled {
        let values = match config.option("initial_layer_fan_speed") {
            crate::project_slice::gcode_emit::wipe_tower::estimate::config::ConfigValue::Ints(
                values,
            ) => values,
            _ => Vec::new(),
        };
        if values.iter().any(|&value| value != -1) {
            let reset = vec![-1i64; values.len()];
            let token = value::encode_ints("initial_layer_fan_speed", &reset);
            value::set_token(config, "initial_layer_fan_speed", &token);
        }
    }
    let variant = value::variant_index(facts) as i32;
    line(
        calls,
        "additional_cooling_fan_speed",
        facts.printer.auxiliary_fan,
        256 + variant,
        "Enable the auxiliary fan in the printer profile to use this setting.",
    );
    let support_air_filtration = facts.printer.support_air_filtration;
    for key in [
        "activate_air_filtration",
        "during_print_exhaust_fan_speed",
        "complete_print_exhaust_fan_speed",
    ] {
        line(
            calls,
            key,
            support_air_filtration,
            -1,
            "The selected printer does not support air filtration.",
        );
    }
    if support_air_filtration {
        let activate = value::bool_at(config, "activate_air_filtration", 0);
        let during = activate && value::bool_at(config, "activate_air_filtration_during_print", 0);
        let completion =
            activate && value::bool_at(config, "activate_air_filtration_on_completion", 0);
        field(
            calls,
            "activate_air_filtration_during_print",
            activate,
            -1,
            "Activate air filtration to edit this setting.",
        );
        field(
            calls,
            "during_print_exhaust_fan_speed",
            during,
            -1,
            "Activate air filtration and enable it during printing to edit the exhaust fan speed.",
        );
        field(
            calls,
            "activate_air_filtration_on_completion",
            activate,
            -1,
            "Activate air filtration to edit this setting.",
        );
        field(
            calls,
            "complete_print_exhaust_fan_speed",
            completion,
            -1,
            "Activate air filtration and enable it on completion to edit the exhaust fan speed.",
        );
    }
}

fn filament_page(
    config: &DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    calls: &mut Vec<ConfigRuleCall>,
) {
    let variant = value::variant_index(facts);
    let variant_i32 = variant as i32;
    let pa = value::bool_at(config, "enable_pressure_advance", variant);
    let pressure_reason = "Enable pressure advance to use this setting.";
    field(
        calls,
        "pressure_advance",
        pa,
        256 + variant_i32,
        pressure_reason,
    );

    let first_layer_key = match facts.project_bed_type {
        Some(ProjectBedType::SupertackPlate) => Some("supertack_plate_temp_initial_layer"),
        Some(ProjectBedType::CoolPlate) => Some("cool_plate_temp_initial_layer"),
        Some(ProjectBedType::TexturedCoolPlate) => Some("textured_cool_plate_temp_initial_layer"),
        Some(ProjectBedType::EngineeringPlate) => Some("eng_plate_temp_initial_layer"),
        Some(ProjectBedType::HighTempPlate) => Some("hot_plate_temp_initial_layer"),
        Some(ProjectBedType::TexturedPeiPlate) => Some("textured_plate_temp_initial_layer"),
        Some(ProjectBedType::DefaultPlate) | None => None,
    };
    let support_multi = first_layer_key.is_none_or(|key| !BED_TEMP_KEYS.contains(&key))
        || facts.is_bbl_printer
        || facts.printer.support_multi_bed_types;
    for &key in BED_TEMP_KEYS {
        line(
            calls,
            key,
            support_multi || first_layer_key == Some(key),
            -1,
            "Select this bed type or enable support for multiple bed types in the printer profile to show its temperature settings.",
        );
    }

    field(calls, "adaptive_pressure_advance", pa, 0, pressure_reason);
    field(
        calls,
        "adaptive_pressure_advance_overhangs",
        pa,
        0,
        pressure_reason,
    );
    let adaptive_pa = value::bool_at(config, "adaptive_pressure_advance", variant);
    let adaptive_reason =
        "Enable pressure advance and adaptive pressure advance to use this setting.";
    for key in [
        "adaptive_pressure_advance_overhangs",
        "adaptive_pressure_advance_model",
        "adaptive_pressure_advance_bridges",
    ] {
        line(calls, key, adaptive_pa && pa, 0, adaptive_reason);
    }

    let pellet = facts.printer.pellet_modded_printer;
    line(
        calls,
        "pellet_flow_coefficient",
        pellet,
        -1,
        "Enable the pellet printer option in the printer profile to use this setting.",
    );
    line(
        calls,
        "filament_diameter",
        !pellet,
        -1,
        "Filament diameter is unavailable for pellet printers.",
    );
    line(
        calls,
        "activate_chamber_temp_control",
        facts.printer.support_chamber_temp_control,
        -1,
        "The selected printer does not support chamber temperature control.",
    );
    let coefficients = value::text_at(config, "volumetric_speed_coefficients", variant);
    field(
        calls,
        "filament_adaptive_volumetric_speed",
        coefficients != "0 0 0 0 0 0",
        256 + variant_i32,
        "Set nonzero volumetric speed coefficients before enabling adaptive volumetric speed.",
    );
}

fn multimaterial(
    config: &DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    calls: &mut Vec<ConfigRuleCall>,
) {
    let variant = value::variant_index(facts);
    let variant_i32 = variant as i32;
    let bbl = facts.is_bbl_printer;
    let bambu_reason = "This setting is unavailable for Bambu Lab printers.";
    field(
        calls,
        "filament_minimal_purge_on_wipe_tower",
        !bbl,
        256 + variant_i32,
        bambu_reason,
    );
    let type1_tower = bbl || facts.printer.wipe_tower_type == WipeTowerType::Type1;
    let has_multiple_nozzle = facts
        .printer
        .extruder_max_nozzle_count
        .iter()
        .any(|value| value.is_some_and(|count| count > 1));
    line(
        calls,
        "filament_prime_volume",
        type1_tower,
        -1,
        "Select wipe tower Type 1 in the printer settings to use this setting.",
    );
    line(
        calls,
        "filament_prime_volume_nc",
        type1_tower && has_multiple_nozzle,
        -1,
        "Select wipe tower Type 1 on a printer whose extruder holds more than one nozzle to use this setting.",
    );
    for key in [
        "filament_loading_speed_start",
        "filament_loading_speed",
        "filament_unloading_speed_start",
        "filament_unloading_speed",
        "filament_toolchange_delay",
        "filament_cooling_moves",
        "filament_cooling_initial_speed",
        "filament_cooling_final_speed",
    ] {
        field(calls, key, !bbl, -1, bambu_reason);
    }
    let ramming = value::bool_at(config, "filament_multitool_ramming", variant);
    let ramming_reason = "Enable multitool ramming to edit this setting.";
    field(
        calls,
        "filament_multitool_ramming_volume",
        ramming,
        256 + variant_i32,
        ramming_reason,
    );
    field(
        calls,
        "filament_multitool_ramming_flow",
        ramming,
        256 + variant_i32,
        ramming_reason,
    );
    let bbl_multi = bbl && facts.printer.nozzle_diameter.len() > 1;
    line(
        calls,
        "long_retractions_when_ec",
        bbl_multi,
        256 + variant_i32,
        "This setting requires a Bambu Lab printer with multiple extruders.",
    );
    let long_ec = value::bool_at(config, "long_retractions_when_ec", variant);
    line(
        calls,
        "retraction_distances_when_ec",
        bbl_multi && long_ec,
        256 + variant_i32,
        "Use a Bambu Lab printer with multiple extruders and enable long retraction when the extruder changes.",
    );
}

pub(super) fn run(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    calls: &mut Vec<ConfigRuleCall>,
) {
    match facts.filament_page {
        FilamentRulePage::Cooling => cooling(config, facts, calls),
        FilamentRulePage::Filament => filament_page(config, facts, calls),
        FilamentRulePage::SettingOverrides => overrides::run(config, facts, calls),
        FilamentRulePage::Multimaterial => multimaterial(config, facts, calls),
    }
}
