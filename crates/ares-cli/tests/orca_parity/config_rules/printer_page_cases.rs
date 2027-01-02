use std::collections::BTreeMap;

use ares_core::config_rules::{
    ConfigRuleCallKind, ConfigRuleFacts, PrinterRuleFacts, PrinterRuleInput, PrinterRulePage,
    printer_toggle_options,
};
use ares_core::{BeltRotationAxis, DynamicPrintConfig, GCodeFlavor, OptionMode, WipeTowerType};

use super::cases::{Case, CaseCall, context};

const BASE_CONFIG: &[(&str, &str)] = &[
    ("gcode_flavor", "marlin"),
    ("nozzle_diameter", "0.4"),
    ("machine_max_junction_deviation", "0"),
    ("belt_printer", "0"),
    ("belt_slice_rotation", "none"),
    ("belt_frame_tilt_decouple", "0"),
    ("support_parallel_printheads", "0"),
    ("bed_exclude_volume_mode", "shared"),
    ("support_cooling_filter", "0"),
    ("auxiliary_fan", "0"),
    ("wipe_tower_type", "type2"),
    ("single_extruder_multi_material", "0"),
    ("manual_filament_change", "0"),
    ("is_imex", "0"),
    ("imex_gantry_count", "1"),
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
];
#[derive(Clone)]
struct Profile {
    mode: OptionMode,
    flavor: GCodeFlavor,
    is_bbl: bool,
    nozzle: Vec<f64>,
    variant: i32,
    wrapping: bool,
    jd: f64,
}

fn facts(profile: &Profile) -> ConfigRuleFacts {
    let mut facts = context(0);
    facts.page = ares_core::config_rules::ConfigRulePage::Global;
    facts.mode = profile.mode;
    facts.variant_index = profile.variant;
    facts.is_bbl_printer = profile.is_bbl;
    facts.printer = PrinterRuleFacts {
        gcode_flavor: profile.flavor,
        belt_printer: false,
        belt_slice_rotation: BeltRotationAxis::None,
        belt_slice_rotation_angle: 0.0,
        machine_max_junction_deviation: profile.jd,
        single_extruder_multi_material: false,
        wipe_tower_type: WipeTowerType::Type2,
        enable_belt_purge_tower: false,
        purge_in_prime_tower: false,
        support_wrapping_detection: profile.wrapping,
        printer_structure: ares_core::PrinterStructure::Undefine,
        min_layer_height: vec![0.05],
        max_layer_height: vec![0.3],
        extruder_max_nozzle_count: vec![Some(1); profile.nozzle.len()],
        auxiliary_fan: false,
        support_air_filtration: false,
        support_multi_bed_types: false,
        pellet_modded_printer: false,
        support_chamber_temp_control: false,
        enable_long_retraction_when_cut: 0,
        nozzle_diameter: profile.nozzle.clone(),
        retract_before_wipe: vec![100.0; profile.variant as usize + 1],
        retract_after_wipe: vec![0.0; profile.variant as usize + 1],
    };
    facts
}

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

fn case(label: String, profile: Profile, overrides: &[(&str, &str)]) -> Case {
    Case {
        label,
        config: config(overrides),
        facts: facts(&profile),
        call: CaseCall::PrinterToggle {
            page: "",
            answers: Vec::new(),
            checkboxes: Vec::new(),
        },
    }
}

fn expert() -> Profile {
    Profile {
        mode: OptionMode::Expert,
        flavor: GCodeFlavor::MarlinFirmware,
        is_bbl: false,
        nozzle: vec![0.4],
        variant: 0,
        wrapping: true,
        jd: 0.0,
    }
}

pub(super) fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let modes = [OptionMode::Simple, OptionMode::Advanced, OptionMode::Expert];
    let flavors = [
        ("x1c", GCodeFlavor::MarlinFirmware, true, vec![0.4], false),
        (
            "h2d",
            GCodeFlavor::MarlinFirmware,
            true,
            vec![0.4, 0.4],
            false,
        ),
        (
            "ender-3",
            GCodeFlavor::MarlinLegacy,
            false,
            vec![0.4],
            false,
        ),
        ("klipper", GCodeFlavor::Klipper, false, vec![0.4], false),
        (
            "reprap-firmware",
            GCodeFlavor::RepRapFirmware,
            false,
            vec![0.4],
            false,
        ),
        (
            "marlin2-jd",
            GCodeFlavor::MarlinFirmware,
            false,
            vec![0.4],
            false,
        ),
        (
            "marlin2-jerk",
            GCodeFlavor::MarlinFirmware,
            false,
            vec![0.4],
            false,
        ),
        ("belt", GCodeFlavor::MarlinFirmware, false, vec![0.4], false),
        (
            "idex",
            GCodeFlavor::MarlinFirmware,
            false,
            vec![0.4, 0.4],
            false,
        ),
    ];
    for (name, flavor, is_bbl, nozzle, wrapping) in &flavors {
        for mode in modes {
            let mut overrides: Vec<(&str, &str)> = Vec::new();
            let jd = if *name == "marlin2-jd" { 0.02 } else { 0.0 };
            let flavor_text = match flavor {
                GCodeFlavor::MarlinLegacy => "marlin",
                GCodeFlavor::Klipper => "klipper",
                GCodeFlavor::RepRapFirmware => "reprapfirmware",
                _ => "marlin2",
            };
            let nozzle_text = nozzle
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",");
            overrides.push(("gcode_flavor", flavor_text));
            overrides.push(("nozzle_diameter", Box::leak(nozzle_text.into_boxed_str())));
            if jd > 0.0 {
                overrides.push(("machine_max_junction_deviation", "0.02"));
            }
            if *name == "belt" {
                overrides.push(("belt_printer", "1"));
                overrides.push(("belt_slice_rotation", "x"));
            }
            if *name == "idex" {
                overrides.push(("is_imex", "1"));
                overrides.push(("imex_gantry_count", "2"));
            }
            if *name == "x1c" || *name == "h2d" {
                overrides.push(("auxiliary_fan", "1"));
            }
            let label = format!("{name}-{}", mode.json_name());
            out.push(case(
                label,
                Profile {
                    mode,
                    flavor: *flavor,
                    is_bbl: *is_bbl,
                    nozzle: nozzle.clone(),
                    variant: 0,
                    wrapping: *wrapping,
                    jd,
                },
                &overrides,
            ));
        }
    }
    let base =
        |label: &str, overrides: &[(&str, &str)]| case(label.to_owned(), expert(), overrides);
    out.extend([
        base(
            "firmware-retraction-wipe",
            &[
                ("use_firmware_retraction", "1"),
                ("wipe", "1"),
                ("retract_before_wipe", "50"),
            ],
        ),
        base(
            "wipe-before-after",
            &[
                ("wipe", "1"),
                ("retract_before_wipe", "50"),
                ("retract_after_wipe", "20"),
            ],
        ),
        base(
            "wipe-before-100",
            &[
                ("wipe", "1"),
                ("retract_before_wipe", "100"),
                ("retract_after_wipe", "0"),
            ],
        ),
        base(
            "wipe-after-100",
            &[
                ("wipe", "1"),
                ("retract_before_wipe", "50"),
                ("retract_after_wipe", "100"),
            ],
        ),
        base("z-hop-zero", &[("z_hop", "0")]),
        base("z-hop-lift", &[("z_hop", "1")]),
        base("retraction-length-zero", &[("retraction_length", "0")]),
        base("resonance-avoidance", &[("resonance_avoidance", "1")]),
        base(
            "emit-off-input-on",
            &[
                ("emit_machine_limits_to_gcode", "0"),
                ("input_shaping_emit", "1"),
            ],
        ),
        base(
            "emit-on-input-off",
            &[
                ("emit_machine_limits_to_gcode", "1"),
                ("input_shaping_emit", "0"),
            ],
        ),
        base(
            "emit-on-input-on",
            &[
                ("emit_machine_limits_to_gcode", "1"),
                ("input_shaping_emit", "1"),
            ],
        ),
        base(
            "semm-on",
            &[
                ("single_extruder_multi_material", "1"),
                ("manual_filament_change", "0"),
            ],
        ),
        base("wipe-tower-type1", &[("wipe_tower_type", "type1")]),
        base("wipe-tower-type2", &[("wipe_tower_type", "type2")]),
        base("support-cooling-filter", &[("support_cooling_filter", "1")]),
        base(
            "parallel-printheads",
            &[("support_parallel_printheads", "1")],
        ),
        base(
            "bed-exclude-per-extruder",
            &[("bed_exclude_volume_mode", "per_extruder")],
        ),
        base(
            "long-retraction-cut",
            &[
                ("long_retractions_when_cut", "1"),
                ("enable_long_retraction_when_cut", "1"),
            ],
        ),
        base(
            "long-retraction-cut-enabled",
            &[("enable_long_retraction_when_cut", "2")],
        ),
        base("z-hop-normal", &[("z_hop_types", "Normal Lift")]),
        base(
            "input-shaping-emit",
            &[
                ("input_shaping_emit", "1"),
                ("emit_machine_limits_to_gcode", "1"),
            ],
        ),
    ]);
    out.push(case(
        "input-shaping-rrf".to_owned(),
        Profile {
            flavor: GCodeFlavor::RepRapFirmware,
            ..expert()
        },
        &[
            ("gcode_flavor", "reprapfirmware"),
            ("input_shaping_emit", "1"),
        ],
    ));
    out.push(case(
        "two-extruder-variant1".to_owned(),
        Profile {
            nozzle: vec![0.4, 0.4],
            variant: 1,
            ..expert()
        },
        &[
            ("nozzle_diameter", "0.4,0.4"),
            ("retraction_length", "0.8,0.8"),
            ("z_hop", "0,1"),
            ("wipe", "0,1"),
        ],
    ));
    out.push(case(
        "belt-expert-decoupled".to_owned(),
        expert(),
        &[
            ("belt_printer", "1"),
            ("belt_slice_rotation", "x"),
            ("belt_frame_tilt_decouple", "1"),
        ],
    ));
    out
}

pub(super) fn check_shaper_values(cases: &[Case]) {
    let mut checked = 0;
    for case in cases {
        if !case.label.starts_with("x1c-") && !case.label.starts_with("reprap-firmware-") {
            continue;
        }
        let mut config = DynamicPrintConfig::full_print_config();
        for (key, value) in &case.config {
            config.set_deserialize_strict(key, value).unwrap();
        }
        let outcome = printer_toggle_options(
            &mut config,
            &case.facts,
            PrinterRuleInput {
                page: PrinterRulePage::Other,
                auto_calculate_flush: false,
                active_extruder: 0,
            },
            &[],
            &[],
        );
        let call = outcome
            .fields
            .calls
            .iter()
            .find(|call| call.key == "input_shaping_type" && call.kind == ConfigRuleCallKind::Line)
            .unwrap();
        let expected: Vec<String> = if case.facts.is_bbl_printer {
            vec!["ZV".to_owned(), "Disable".to_owned()]
        } else {
            [
                "Default", "MZV", "ZVD", "ZVDD", "ZVDDD", "EI2", "EI3", "DAA", "Disable",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect()
        };
        assert_eq!(call.values, expected, "{}", case.label);
        checked += 1;
    }
    assert_eq!(checked, 6);
}
