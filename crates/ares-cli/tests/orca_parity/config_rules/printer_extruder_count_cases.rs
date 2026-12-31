use std::collections::BTreeMap;

use ares_core::OptionMode;
use ares_core::config_rules::ConfigRuleFacts;

use super::cases::{Case, CaseCall, context};

#[derive(Clone, Debug)]
pub struct ExtruderCountCall {
    pub page: &'static str,
    pub count: usize,
    pub active_extruder: i32,
    pub auto_calculate_flush: bool,
    pub answers: Vec<&'static str>,
    pub checkboxes: Vec<bool>,
}

fn facts() -> ConfigRuleFacts {
    let mut facts = context(0);
    facts.is_bbl_printer = false;
    facts.mode = OptionMode::Expert;
    facts.variant_index = 0;
    facts.printer.nozzle_diameter = vec![0.4];
    facts.printer.support_wrapping_detection = true;
    facts
}

fn config(entries: &[(&'static str, &'static str)]) -> BTreeMap<&'static str, String> {
    entries
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect()
}

fn count_case(label: &str, count: usize, entries: &[(&'static str, &'static str)]) -> Case {
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts: facts(),
        call: CaseCall::PrinterExtruderCount(ExtruderCountCall {
            page: "basic_information",
            count,
            active_extruder: 0,
            auto_calculate_flush: false,
            answers: Vec::new(),
            checkboxes: Vec::new(),
        }),
    }
}

const ONE_EXTRUDER: &[(&'static str, &'static str)] = &[
    ("extruder_variant_list", "Direct Drive Standard"),
    ("printer_extruder_id", "1"),
    ("printer_extruder_variant", "Direct Drive Standard"),
    ("extruder_type", "Direct Drive"),
    ("nozzle_diameter", "0.4"),
    ("min_layer_height", "0.1"),
    ("max_layer_height", "0.2"),
    ("extruder_offset", "1x2"),
    ("extruder_colour", "#ff0000"),
    ("retraction_length", "0.8"),
    ("z_hop", "0.4"),
    ("retract_before_wipe", "100"),
    ("long_retractions_when_cut", "0"),
    ("machine_max_acceleration_x", "1000"),
    ("machine_max_junction_deviation", "0.02"),
    ("single_extruder_multi_material", "0"),
];

pub fn cases() -> Vec<Case> {
    vec![
        count_case(
            "extruder count one to two resizes the printer vectors",
            2,
            ONE_EXTRUDER,
        ),
        count_case(
            "extruder count expands comma-separated variant groups",
            2,
            &[
                (
                    "extruder_variant_list",
                    "Direct Drive Standard,Direct Drive High Flow",
                ),
                ("extruder_type", "Direct Drive"),
                ("nozzle_diameter", "0.4"),
                ("retraction_length", "0.8"),
                ("machine_max_acceleration_x", "1000"),
                ("single_extruder_multi_material", "0"),
            ],
        ),
        count_case(
            "extruder count two to one truncates the printer vectors",
            1,
            &[
                (
                    "extruder_variant_list",
                    "Direct Drive Standard,Direct Drive Standard",
                ),
                ("printer_extruder_id", "1,1"),
                (
                    "printer_extruder_variant",
                    "Direct Drive Standard,Direct Drive Standard",
                ),
                ("extruder_type", "Direct Drive,Direct Drive"),
                ("nozzle_diameter", "0.4,0.6"),
                ("min_layer_height", "0.1,0.2"),
                ("max_layer_height", "0.2,0.3"),
                ("extruder_offset", "1x2,3x4"),
                ("extruder_colour", "#ff0000,#00ff00"),
                ("retraction_length", "0.8,1.2"),
                ("z_hop", "0.4,0.6"),
                ("retract_before_wipe", "100,90"),
                ("long_retractions_when_cut", "0,1"),
                ("machine_max_acceleration_x", "1000,1200"),
                ("machine_max_junction_deviation", "0.02,0.03"),
                ("single_extruder_multi_material", "0"),
            ],
        ),
        count_case(
            "extruder count unchanged leaves config and options",
            1,
            ONE_EXTRUDER,
        ),
    ]
}
