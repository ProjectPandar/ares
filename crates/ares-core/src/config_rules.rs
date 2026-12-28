//! UI-free ports of `OrcaSlicer/src/slic3r/GUI/ConfigManipulation.cpp` rules.

mod facts;
mod print_toggle;

pub use facts::{ConfigRuleFacts, ConfigRulePage, PrinterRuleFacts};
pub use print_toggle::{ConfigRuleCall, ConfigRuleCallKind, ConfigRuleChange, ConfigRuleOutcome};

use crate::DynamicPrintConfig;

/// `ConfigManipulation::toggle_print_fff_options` (`ConfigManipulation.cpp:769-1370`).
///
/// Applies the inline value normalizations to `config` and returns every visibility,
/// enabled and label call in source order together with the changed option tokens.
pub fn print_fff_rules(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    print_toggle::toggle_print_fff_options(config, facts)
}
