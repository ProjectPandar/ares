use ares_core::config_rules::ConfigRuleFacts;

use super::super::cases::{Case, CaseCall};
use super::config;

pub(super) fn change(
    (label, page, opt_key, value): (&str, &'static str, &'static str, &'static str),
    entries: &[(&'static str, &'static str)],
    mut base: ConfigRuleFacts,
    (auto_calculate_flush, answers): (bool, &[&'static str]),
) -> Case {
    base.printer.nozzle_diameter = vec![0.4];
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts: base,
        call: CaseCall::PrinterChange {
            page,
            opt_key,
            value,
            auto_calculate_flush,
            active_extruder: 0,
            answers: answers.to_vec(),
            checkboxes: Vec::new(),
        },
    }
}
