//! Upstream `ConfigManipulation` value-change dialogs and corrections.

mod layer_height;
mod session;
mod spiral;
mod tab;
mod update;

use crate::DynamicPrintConfig;
use crate::config_rules::{ConfigRuleChange, ConfigRuleFacts};

pub use session::{AppConfigWrite, DialogAnswer, DialogButtons, DialogChoice, DialogMessage};

/// Outcome of one value-change rule invocation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValueChangeOutcome {
    pub messages: Vec<DialogMessage>,
    pub changes: Vec<ConfigRuleChange>,
    pub app_config_writes: Vec<AppConfigWrite>,
    pub result: ValueChangeResult,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ValueChangeResult {
    #[default]
    None,
    LayerHeight(bool),
    SpiralAnswer(DialogAnswer),
}

/// `ConfigManipulation::update_print_fff_config` (`ConfigManipulation.cpp:339-745`).
pub fn update_print_fff_config(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ValueChangeOutcome {
    let mut session = session::Session::new(config, facts, answers, checkboxes);
    update::run(&mut session);
    session.finish()
}

/// `ConfigManipulation::check_layer_height` (`:295-339`).
pub fn check_layer_height(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ValueChangeOutcome {
    let mut session = session::Session::new(config, facts, answers, checkboxes);
    let adjusted = layer_height::check_layer_height(&mut session);
    session.result = ValueChangeResult::LayerHeight(adjusted);
    session.finish()
}

/// `ConfigManipulation::show_spiral_mode_settings_dialog` (`:1449-1468`).
pub fn show_spiral_mode_settings_dialog(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    is_object_config: bool,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ValueChangeOutcome {
    let mut session = session::Session::new(config, facts, answers, checkboxes);
    let answer = spiral::show_dialog(&mut session, is_object_config);
    session.result = ValueChangeResult::SpiralAnswer(answer);
    session.finish()
}

/// The `Tab::on_value_change` span (`Tab.cpp:2425-2506`).
pub fn tab_value_change(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    opt_key: &str,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ValueChangeOutcome {
    let mut session = session::Session::new(config, facts, answers, checkboxes);
    tab::run(&mut session, opt_key);
    session.finish()
}
