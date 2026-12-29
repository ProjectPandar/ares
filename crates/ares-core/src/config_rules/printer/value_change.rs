use crate::config_rules::{ConfigChangeOutcome, ConfigRuleFacts, DialogAnswer, ValueChangeState};

use super::PrinterRuleInput;

/// `TabPrinter::on_value_change` plus the printer branches of `Tab::on_value_change`.
pub fn printer_change(
    _config: &mut crate::DynamicPrintConfig,
    _facts: &ConfigRuleFacts,
    _state: &mut ValueChangeState,
    _input: PrinterRuleInput,
    _opt_key: &str,
    _answers: &[DialogAnswer],
    _checkboxes: &[bool],
) -> ConfigChangeOutcome {
    ConfigChangeOutcome::default()
}
