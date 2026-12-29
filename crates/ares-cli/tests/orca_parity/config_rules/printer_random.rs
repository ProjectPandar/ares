use std::collections::BTreeMap;

use ares_core::OptionMode;
use ares_core::config_rules::ConfigRuleFacts;

use super::cases::{Case, CaseCall, context};
use super::tokens::Rng;

const PAGES: &[&str] = &[
    "basic_information",
    "machine_gcode",
    "multimaterial",
    "extruder",
    "motion_ability",
];

fn random_facts(rng: &mut Rng, index: usize) -> ConfigRuleFacts {
    let mut facts = context(index);
    facts.mode = [
        OptionMode::Simple,
        OptionMode::Advanced,
        OptionMode::Expert,
        OptionMode::Develop,
    ][(rng.next() % 4) as usize];
    facts.is_bbl_printer = rng.next() & 1 == 0;
    facts.variant_index = (rng.next() % 2) as i32;
    facts.printer.nozzle_diameter = if rng.next() & 1 == 0 {
        vec![0.4]
    } else {
        vec![0.4, 0.4]
    };
    facts.printer.support_wrapping_detection = rng.next() & 1 == 0;
    facts
}

fn random_entries(rng: &mut Rng) -> BTreeMap<&'static str, String> {
    let mut entries = BTreeMap::new();
    let bools = [
        "belt_printer",
        "support_parallel_printheads",
        "support_cooling_filter",
        "single_extruder_multi_material",
        "manual_filament_change",
        "is_imex",
        "use_firmware_retraction",
        "wipe",
        "resonance_avoidance",
        "emit_machine_limits_to_gcode",
        "input_shaping_emit",
        "enable_long_retraction_when_cut",
        "auxiliary_fan",
        "support_air_filtration",
    ];
    for key in bools {
        if rng.next() & 1 == 0 {
            entries.insert(key, if rng.next() & 1 == 0 { "0" } else { "1" }.to_owned());
        }
    }
    for (key, values) in [
        (
            "gcode_flavor",
            &["marlin", "klipper", "reprapfirmware", "marlin2"][..],
        ),
        (
            "input_shaping_type",
            &["Default", "ZV", "ZVD", "ZVDD", "EI2", "DAA", "Disable"][..],
        ),
        ("belt_slice_rotation", &["none", "x", "y", "z"][..]),
        ("wipe_tower_type", &["type1", "type2"][..]),
        ("imex_gantry_count", &["1", "2"][..]),
        ("imex_tools_per_gantry", &["1", "2"][..]),
        (
            "imex_tool_layout",
            &["front-left", "front-right", "rear-left", "rear-right"][..],
        ),
        (
            "z_hop_types",
            &["Normal Lift", "Spiral Lift", "Slope Lift"][..],
        ),
        ("bed_exclude_volume_mode", &["shared", "per_extruder"][..]),
        ("retraction_length", &["0", "0.8", "1.2"][..]),
        ("retract_before_wipe", &["0", "50", "100"][..]),
        ("retract_after_wipe", &["0", "50", "100"][..]),
        ("retract_length_toolchange", &["0", "0.5"][..]),
        ("enable_long_retraction_when_cut", &["0", "1", "2"][..]),
        ("machine_max_junction_deviation", &["0", "0.05"][..]),
        ("nozzle_diameter", &["0.4", "0.4,0.4"][..]),
        ("min_layer_height", &["0.1,0.2", "0.05"][..]),
        ("max_layer_height", &["0.3,0.4", "0.2"][..]),
        ("parallel_printheads_count", &["0", "2"][..]),
    ] {
        let token = values[(rng.next() % values.len() as u64) as usize];
        entries.insert(key, token.to_owned());
    }
    entries
}

pub fn toggle_random_cases(count: usize) -> Vec<Case> {
    let mut rng = Rng::new(0x665e_2026_1229);
    let answers = ["ok", "yes", "no"];
    (0..count)
        .map(|index| {
            let facts = random_facts(&mut rng, index);
            let page = PAGES[(rng.next() % PAGES.len() as u64) as usize];
            let answer_count = (rng.next() % 3) as usize;
            let scripted: Vec<&'static str> = (0..answer_count)
                .map(|_| answers[(rng.next() % answers.len() as u64) as usize])
                .collect();
            Case {
                label: format!("printer toggle random {index}"),
                config: random_entries(&mut rng),
                facts,
                call: CaseCall::PrinterToggle {
                    page,
                    answers: scripted,
                    checkboxes: Vec::new(),
                },
            }
        })
        .collect()
}

pub fn change_random_cases(count: usize) -> Vec<Case> {
    let mut rng = Rng::new(0x665f_2026_1229);
    let keys = [
        ("retract_after_wipe#0", "70"),
        ("retract_before_wipe#0", "150"),
        ("long_retractions_when_cut#0", "1"),
        ("single_extruder_multi_material", "0"),
        ("min_layer_height#0", "0.15"),
        ("max_layer_height#0", "0.25"),
        ("gcode_flavor", "klipper"),
        ("bed_exclude_volume_mode", "per_extruder"),
        ("pellet_flow_coefficient", "0.5"),
        ("filament_diameter", "1.75"),
        ("enable_prime_tower", "0"),
    ];
    (0..count)
        .map(|index| {
            let facts = random_facts(&mut rng, index);
            let page = PAGES[(rng.next() % PAGES.len() as u64) as usize];
            let (opt_key, value) = keys[(rng.next() % keys.len() as u64) as usize];
            let mut entries = random_entries(&mut rng);
            entries.insert(opt_key.split('#').next().unwrap(), value.to_owned());
            let active_extruder = facts.variant_index.max(0);
            Case {
                label: format!("printer change random {index}"),
                config: entries,
                facts,
                call: CaseCall::PrinterChange {
                    page,
                    opt_key,
                    value,
                    auto_calculate_flush: rng.next() & 1 == 0,
                    active_extruder,
                    answers: vec![["yes", "no", "ok"][(rng.next() % 3) as usize]],
                    checkboxes: Vec::new(),
                },
            }
        })
        .collect()
}
