use std::collections::BTreeMap;

use ares_core::OptionMode;
use ares_core::config_rules::ConfigRuleFacts;

use super::cases::{Case, CaseCall, context};

#[derive(Clone, Debug)]
pub struct PrinterUpdateCall {
    pub page: &'static str,
    pub auto_calculate_flush: bool,
    pub active_extruder: i32,
    pub was_belt_printer: bool,
    pub belt_synced_tilt_x: f64,
    pub belt_synced_tilt_y: f64,
    pub preset_loaded: bool,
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

fn update_case(
    label: &str,
    entries: &[(&'static str, &'static str)],
    state: (bool, f64, f64),
    preset_loaded: bool,
) -> Case {
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts: facts(),
        call: CaseCall::PrinterUpdate(PrinterUpdateCall {
            page: "basic_information",
            auto_calculate_flush: false,
            active_extruder: 0,
            was_belt_printer: state.0,
            belt_synced_tilt_x: state.1,
            belt_synced_tilt_y: state.2,
            preset_loaded,
            answers: Vec::new(),
            checkboxes: Vec::new(),
        }),
    }
}

pub fn cases() -> Vec<Case> {
    vec![
        update_case(
            "belt X rotation derives build plate tilt X",
            &[
                ("belt_printer", "1"),
                ("belt_slice_rotation", "x"),
                ("belt_slice_rotation_angle", "30"),
                ("build_plate_tilt_x", "0"),
                ("build_plate_tilt_y", "0"),
            ],
            (false, 0.0, 0.0),
            false,
        ),
        update_case(
            "belt Y rotation derives absolute build plate tilt Y",
            &[
                ("belt_printer", "1"),
                ("belt_slice_rotation", "y"),
                ("belt_slice_rotation_angle", "-45"),
                ("build_plate_tilt_x", "0"),
                ("build_plate_tilt_y", "0"),
            ],
            (false, 0.0, 0.0),
            false,
        ),
        update_case(
            "belt Z rotation clears both build plate tilt axes",
            &[
                ("belt_printer", "1"),
                ("belt_slice_rotation", "z"),
                ("belt_slice_rotation_angle", "45"),
                ("build_plate_tilt_x", "30"),
                ("build_plate_tilt_y", "5"),
            ],
            (true, 30.0, 5.0),
            false,
        ),
        update_case(
            "belt off preserves a manual build plate tilt",
            &[
                ("belt_printer", "0"),
                ("build_plate_tilt_x", "45"),
                ("build_plate_tilt_y", "0"),
            ],
            (true, 30.0, 0.0),
            false,
        ),
        update_case(
            "belt off clears the last synced build plate tilt",
            &[
                ("belt_printer", "0"),
                ("build_plate_tilt_x", "30"),
                ("build_plate_tilt_y", "5"),
            ],
            (true, 30.0, 5.0),
            false,
        ),
        update_case(
            "preset load seeds belt tracking before update",
            &[
                ("belt_printer", "0"),
                ("build_plate_tilt_x", "30"),
                ("build_plate_tilt_y", "5"),
            ],
            (true, 30.0, 5.0),
            true,
        ),
    ]
}
