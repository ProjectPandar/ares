//! UI-free ports of `OrcaSlicer/src/slic3r/GUI/ConfigManipulation.cpp` rules.

pub(crate) mod facts;
mod filament;
mod print_toggle;
pub(crate) mod printer;
mod value_change;

pub use facts::{
    ConfigRuleFacts, ConfigRulePage, FilamentRuleFacts, FilamentRulePage,
    PLATE_FILAMENT_SELECTOR_KEYS, PRINTER_RULE_KEYS, PrinterRuleFacts, PrinterRulePage,
    config_from_option_map, plate_filament_selector_defaults,
};
pub use filament::{filament_change, filament_toggle_options, filament_update};
pub use print_toggle::{ConfigRuleCall, ConfigRuleCallKind, ConfigRuleChange, ConfigRuleOutcome};
pub use printer::{
    PrinterRuleInput, printer_change, printer_extruder_count, printer_preset_loaded,
    printer_toggle_options, printer_update,
};
pub use value_change::{
    AppConfigWrite, ConfigChangeOutcome, DialogAnswer, DialogButtons, DialogChoice, DialogMessage,
    RuleRun, ValueChangeOutcome, ValueChangeResult, ValueChangeState, change_print_fff_config,
    check_layer_height, fields_print_fff_config, open_print_fff_config,
    show_spiral_mode_settings_dialog, tab_value_change, update_print_fff_config,
};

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
