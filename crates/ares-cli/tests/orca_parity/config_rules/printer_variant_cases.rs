use std::collections::BTreeMap;

use ares_core::OptionMode;
use ares_core::config_rules::ConfigRuleFacts;

use super::cases::{Case, CaseCall, context};

fn facts(bbl: bool) -> ConfigRuleFacts {
    let mut facts = context(0);
    facts.is_bbl_printer = bbl;
    facts.mode = OptionMode::Expert;
    facts.variant_index = 2;
    facts.printer.nozzle_diameter = vec![0.4, 0.4];
    facts.printer.support_wrapping_detection = true;
    facts
}

fn config(entries: &[(&'static str, &'static str)]) -> BTreeMap<&'static str, String> {
    entries
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect()
}

fn second_extruder_case(
    label: &str,
    opt_key: &'static str,
    value: &'static str,
    entries: &[(&'static str, &'static str)],
    bbl: bool,
) -> Case {
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts: facts(bbl),
        call: CaseCall::PrinterChange {
            page: "extruder",
            opt_key,
            value,
            auto_calculate_flush: false,
            active_extruder: 1,
            answers: vec!["ok"],
            checkboxes: Vec::new(),
        },
    }
}

pub fn cases() -> Vec<Case> {
    vec![
        second_extruder_case(
            "change second extruder retract before wipe clamps variant slot",
            "retract_before_wipe#0",
            "150",
            &[
                ("nozzle_diameter", "0.4,0.4"),
                ("retract_before_wipe", "50,60,70,80"),
                ("retract_after_wipe", "10,20,30,40"),
            ],
            false,
        ),
        second_extruder_case(
            "change second extruder min layer height propagates from active extruder",
            "min_layer_height#0",
            "0.25",
            &[
                ("nozzle_diameter", "0.4,0.4"),
                ("min_layer_height", "0.1,0.2"),
            ],
            true,
        ),
        second_extruder_case(
            "change second extruder long retractions warns from variant slot",
            "long_retractions_when_cut#0",
            "1",
            &[
                ("nozzle_diameter", "0.4,0.4"),
                ("long_retractions_when_cut", "0,0,0,0"),
            ],
            false,
        ),
    ]
}
