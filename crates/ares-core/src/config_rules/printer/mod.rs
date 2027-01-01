//! `TabPrinter::toggle_options` (`Tab.cpp:6758-7125`): visible/enabled rules of
//! the printer settings window, in source order, split by page.

mod basic;
mod extruder;
mod gcode;
mod motion;
mod multimaterial;

use super::print_toggle::Toggle;
use super::{ConfigRuleFacts, ConfigRuleOutcome};
use crate::DynamicPrintConfig;

pub fn printer_toggle_options(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    let mut toggle = Toggle {
        config,
        facts,
        calls: Vec::new(),
        changes: Vec::new(),
        reload: None,
    };
    basic::run(&mut toggle);
    gcode::run(&mut toggle);
    multimaterial::run(&mut toggle);
    extruder::run(&mut toggle);
    motion::run(&mut toggle);
    ConfigRuleOutcome {
        calls: toggle.calls,
        changes: toggle.changes,
    }
}
