use std::collections::BTreeMap;

use ares_core::config_rules::{ConfigRuleFacts, PrinterRuleFacts, PrinterRulePage};
use ares_core::{BeltRotationAxis, GCodeFlavor, OptionMode, WipeTowerType};

use super::cases::{Case, CaseCall, context};
use super::printer_update_cases::PrinterUpdateCall;

const BASE_CONFIG: &[(&str, &str)] = &[
    ("gcode_flavor", "marlin2"),
    ("nozzle_diameter", "0.4"),
    ("machine_max_junction_deviation", "0"),
    ("belt_printer", "0"),
    ("belt_slice_rotation", "none"),
    ("belt_slice_rotation_angle", "0"),
    ("build_plate_tilt_x", "0"),
    ("build_plate_tilt_y", "0"),
    ("support_parallel_printheads", "0"),
    ("parallel_printheads_count", "1"),
    (
        "parallel_printheads_bed_exclude_areas",
        "0x0,10x0,10x10|0x0,20x0,20x20",
    ),
    ("bed_exclude_volume_mode", "shared"),
    ("bed_exclude_area", "0x0,10x0,10x10"),
    ("bed_exclude_volumes", ""),
    ("extruder_bed_exclude_volumes", ""),
    ("support_cooling_filter", "0"),
    ("auxiliary_fan", "0"),
    ("wipe_tower_type", "type2"),
    ("single_extruder_multi_material", "0"),
    ("purge_in_prime_tower", "0"),
    ("manual_filament_change", "0"),
    ("is_imex", "0"),
    ("imex_gantry_count", "1"),
    ("imex_tool_layout", "front-left"),
    ("use_firmware_retraction", "0"),
    ("retraction_length", "0.8"),
    ("z_hop", "0"),
    ("wipe", "0"),
    ("retract_before_wipe", "100"),
    ("retract_after_wipe", "0"),
    ("retract_length_toolchange", "10"),
    ("long_retractions_when_cut", "0"),
    ("enable_long_retraction_when_cut", "0"),
    ("z_hop_types", "Slope Lift"),
    ("emit_machine_limits_to_gcode", "1"),
    ("resonance_avoidance", "0"),
    ("input_shaping_emit", "0"),
    ("input_shaping_type", "Default"),
    ("printable_height", "100"),
    ("min_layer_height", "0.05"),
    ("max_layer_height", "0.3"),
];

fn config(overrides: &[(&str, &str)]) -> BTreeMap<&'static str, String> {
    let mut values: BTreeMap<&'static str, String> = BASE_CONFIG
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect();
    for (key, value) in overrides {
        let key = BASE_CONFIG
            .iter()
            .find(|(base, _)| base == key)
            .map(|(base, _)| *base)
            .unwrap();
        values.insert(key, (*value).to_owned());
    }
    values
}

fn facts(
    page: PrinterRulePage,
    flavor: GCodeFlavor,
    is_bbl: bool,
    nozzle: Vec<f64>,
    variant: i32,
) -> ConfigRuleFacts {
    let mut facts = context(0);
    facts.printer_page = page;
    facts.mode = OptionMode::Expert;
    facts.variant_index = variant;
    facts.is_bbl_printer = is_bbl;
    facts.printer = PrinterRuleFacts {
        gcode_flavor: flavor,
        belt_printer: false,
        belt_slice_rotation: BeltRotationAxis::None,
        belt_slice_rotation_angle: 0.0,
        machine_max_junction_deviation: 0.0,
        single_extruder_multi_material: false,
        wipe_tower_type: WipeTowerType::Type2,
        enable_belt_purge_tower: false,
        purge_in_prime_tower: false,
        support_wrapping_detection: true,
        printer_structure: ares_core::PrinterStructure::Undefine,
        min_layer_height: vec![0.05; nozzle.len()],
        max_layer_height: vec![0.3; nozzle.len()],
        extruder_max_nozzle_count: vec![Some(1); nozzle.len()],
        auxiliary_fan: false,
        support_air_filtration: false,
        support_multi_bed_types: false,
        pellet_modded_printer: false,
        support_chamber_temp_control: false,
        enable_long_retraction_when_cut: 0,
        nozzle_diameter: nozzle,
        retract_before_wipe: vec![100.0; variant as usize + 1],
        retract_after_wipe: vec![0.0; variant as usize + 1],
    };
    facts
}

fn page_token(page: PrinterRulePage) -> &'static str {
    match page {
        PrinterRulePage::BasicInformation => "basic_information",
        PrinterRulePage::MachineGcode => "machine_gcode",
        PrinterRulePage::Multimaterial => "multimaterial",
        PrinterRulePage::Extruder => "extruder",
        PrinterRulePage::MotionAbility => "motion_ability",
        PrinterRulePage::Other => "",
    }
}

fn update_case(
    label: &str,
    page: PrinterRulePage,
    overrides: &[(&str, &str)],
    answers: Vec<&'static str>,
) -> Case {
    Case {
        label: label.to_owned(),
        config: config(overrides),
        facts: facts(page, GCodeFlavor::MarlinFirmware, false, vec![0.4], 0),
        call: CaseCall::PrinterUpdate(PrinterUpdateCall {
            page: page_token(page),
            auto_calculate_flush: false,
            active_extruder: 0,
            was_belt_printer: false,
            belt_synced_tilt_x: 0.0,
            belt_synced_tilt_y: 0.0,
            preset_loaded: false,
            answers,
            checkboxes: Vec::new(),
        }),
    }
}

fn change_case(
    label: &str,
    page: PrinterRulePage,
    change: (&'static str, &'static str),
    overrides: &[(&str, &str)],
    answers: Vec<&'static str>,
) -> Case {
    let (opt_key, value) = change;
    Case {
        label: label.to_owned(),
        config: config(overrides),
        facts: facts(page, GCodeFlavor::MarlinFirmware, false, vec![0.4], 0),
        call: CaseCall::PrinterChange {
            page: page_token(page),
            opt_key,
            value,
            auto_calculate_flush: false,
            active_extruder: 0,
            answers,
            checkboxes: Vec::new(),
        },
    }
}

pub(super) fn cases() -> Vec<Case> {
    vec![
        update_case(
            "toggle-multimaterial-manual",
            PrinterRulePage::Multimaterial,
            &[("manual_filament_change", "1")],
            Vec::new(),
        ),
        update_case(
            "toggle-multimaterial-imex",
            PrinterRulePage::Multimaterial,
            &[
                ("is_imex", "1"),
                ("imex_gantry_count", "1"),
                ("imex_tool_layout", "rear-left"),
            ],
            Vec::new(),
        ),
        update_case(
            "toggle-extruder-fw-yes",
            PrinterRulePage::Extruder,
            &[
                ("use_firmware_retraction", "1"),
                ("wipe", "1"),
                ("retract_before_wipe", "50"),
            ],
            vec!["yes"],
        ),
        update_case(
            "toggle-extruder-fw-no",
            PrinterRulePage::Extruder,
            &[
                ("use_firmware_retraction", "1"),
                ("wipe", "1"),
                ("retract_before_wipe", "50"),
            ],
            vec!["no"],
        ),
        update_case(
            "toggle-motion-reset",
            PrinterRulePage::MotionAbility,
            &[("input_shaping_type", "Default")],
            Vec::new(),
        ),
        update_case(
            "update-belt-sync",
            PrinterRulePage::BasicInformation,
            &[
                ("belt_printer", "1"),
                ("belt_slice_rotation", "x"),
                ("belt_slice_rotation_angle", "30"),
            ],
            Vec::new(),
        ),
        change_case(
            "change-gcode-flavor-reset",
            PrinterRulePage::BasicInformation,
            ("gcode_flavor", "marlin2"),
            &[("input_shaping_type", "Default")],
            Vec::new(),
        ),
        change_case(
            "change-wipe-clamp",
            PrinterRulePage::Extruder,
            ("retract_before_wipe#0", "120"),
            &[("retract_before_wipe", "120"), ("retract_after_wipe", "0")],
            Vec::new(),
        ),
        change_case(
            "change-wipe-limit",
            PrinterRulePage::Extruder,
            ("retract_before_wipe#0", "50"),
            &[("retract_before_wipe", "50"), ("retract_after_wipe", "60")],
            Vec::new(),
        ),
        change_case(
            "change-bed-exclude-mode",
            PrinterRulePage::BasicInformation,
            ("bed_exclude_volume_mode", "per_extruder"),
            &[
                ("bed_exclude_volume_mode", "per_extruder"),
                ("bed_exclude_volumes", "0x0,10x0,10x10"),
                ("extruder_bed_exclude_volumes", ""),
                ("nozzle_diameter", "0.4,0.4"),
            ],
            Vec::new(),
        ),
        change_case(
            "change-single-extruder-off",
            PrinterRulePage::Multimaterial,
            ("single_extruder_multi_material", "0"),
            &[
                ("single_extruder_multi_material", "0"),
                ("purge_in_prime_tower", "0"),
                ("purge_in_prime_tower", "1"),
            ],
            Vec::new(),
        ),
        change_case(
            "change-parallel-printheads",
            PrinterRulePage::BasicInformation,
            ("parallel_printheads_count", "2"),
            &[
                ("support_parallel_printheads", "1"),
                ("parallel_printheads_count", "2"),
            ],
            Vec::new(),
        ),
        change_case(
            "change-bbl-layer-height",
            PrinterRulePage::Extruder,
            ("min_layer_height#1", "0.1"),
            &[
                ("nozzle_diameter", "0.4,0.4"),
                ("min_layer_height", "0.05,0.1"),
            ],
            Vec::new(),
        ),
    ]
}
