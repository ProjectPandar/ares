use super::ConfigRuleFacts;
use crate::DynamicPrintConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigRuleCallKind {
    Field,
    Line,
    Label,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigRuleCall {
    pub key: &'static str,
    pub kind: ConfigRuleCallKind,
    pub enabled: Option<bool>,
    pub index: i32,
    pub reason: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigRuleChange {
    pub key: &'static str,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigRuleOutcome {
    pub calls: Vec<ConfigRuleCall>,
    pub changes: Vec<ConfigRuleChange>,
}

pub(super) fn toggle_print_fff_options(
    _config: &mut DynamicPrintConfig,
    _facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    ConfigRuleOutcome::default()
}
