//! Upstream `ConfigManipulation` value-change dialogs and corrections.

mod layer_height;
mod printer;
mod session;
mod spiral;
mod tab;
mod update;

use crate::DynamicPrintConfig;
use crate::config_rules::{ConfigRuleChange, ConfigRuleFacts, ConfigRuleOutcome, print_fff_rules};

pub use printer::{printer_change, printer_update};
pub use session::{AppConfigWrite, DialogAnswer, DialogButtons, DialogChoice, DialogMessage};

/// Mutable page/process state of the upstream `ConfigManipulation` object. Callers own it and
/// pass it through every call so the latches and remembered values persist.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValueChangeState {
    /// `ConfigManipulation::m_support_material_overhangs_queried` (`:607-622`).
    pub support_material_overhangs_queried: bool,
    /// Function-static `s_mixed_sublayer_warned` (`:662-690`), shared by all pages.
    pub mixed_sublayer_warned: bool,
    /// `Tab::m_last_sparse_infill_rotate_template_value` (`:2507-2537`).
    pub last_sparse_infill_rotate_template_value: String,
    /// `TabPrinter::m_was_belt_printer`, `m_belt_synced_tilt_{x,y}` (`Tab.cpp:737-739`).
    pub printer_was_belt: bool,
    pub printer_belt_synced_tilt_x: f64,
    pub printer_belt_synced_tilt_y: f64,
}

/// One rule invocation's inputs: typed facts, caller-owned state and the dialog answers.
pub struct RuleRun<'a> {
    pub facts: &'a ConfigRuleFacts,
    pub state: &'a mut ValueChangeState,
    pub answers: &'a [DialogAnswer],
    pub checkboxes: &'a [bool],
}

/// Outcome of one combined process change/open rule evaluation: value changes plus field states.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigChangeOutcome {
    pub messages: Vec<DialogMessage>,
    pub changes: Vec<ConfigRuleChange>,
    pub app_config_writes: Vec<AppConfigWrite>,
    pub result: ValueChangeResult,
    pub fields: ConfigRuleOutcome,
}

/// Outcome of one value-change rule invocation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValueChangeOutcome {
    pub messages: Vec<DialogMessage>,
    pub changes: Vec<ConfigRuleChange>,
    pub app_config_writes: Vec<AppConfigWrite>,
    pub result: ValueChangeResult,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ValueChangeResult {
    #[default]
    None,
    LayerHeight(bool),
    SpiralAnswer(DialogAnswer),
}

/// `ConfigManipulation::update_print_fff_config` (`ConfigManipulation.cpp:339-745`).
pub fn update_print_fff_config(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
) -> ValueChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let mut session = session::Session::new(config, facts, state, answers, checkboxes);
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
    let mut state = ValueChangeState::default();
    let mut session = session::Session::new(config, facts, &mut state, answers, checkboxes);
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
    let mut state = ValueChangeState::default();
    let mut session = session::Session::new(config, facts, &mut state, answers, checkboxes);
    let answer = spiral::show_dialog(&mut session, is_object_config);
    session.result = ValueChangeResult::SpiralAnswer(answer);
    session.finish()
}

/// The `Tab::on_value_change` span (`Tab.cpp:2256-2542`).
pub fn tab_value_change(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    opt_key: &str,
) -> ValueChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let mut session = session::Session::new(config, facts, state, answers, checkboxes);
    tab::run(&mut session, opt_key);
    session.finish()
}

fn merge_changes(
    initial: &DynamicPrintConfig,
    config: &DynamicPrintConfig,
    keys: impl Iterator<Item = &'static str>,
) -> Vec<ConfigRuleChange> {
    let mut seen = Vec::new();
    let mut changes = Vec::new();
    for key in keys {
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let before = initial.token(key);
        let after = config.token(key);
        if before != after
            && let Some(value) = after
        {
            changes.push(ConfigRuleChange {
                key,
                value: value.to_owned(),
            });
        }
    }
    changes
}

fn finish_combined(
    initial: DynamicPrintConfig,
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    mut outcome: ValueChangeOutcome,
) -> ConfigChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let mut consumed = outcome.messages.len();
    let mut reload = |config: &mut DynamicPrintConfig, facts: &ConfigRuleFacts| {
        let start = consumed;
        let rest_answers = answers.get(start..).unwrap_or(&[]);
        let rest_checkboxes = checkboxes.get(start..).unwrap_or(&[]);
        let nested = update_print_fff_config(
            config,
            RuleRun {
                facts,
                state: &mut *state,
                answers: rest_answers,
                checkboxes: rest_checkboxes,
            },
        );
        consumed += nested.messages.len();
        outcome.messages.extend(nested.messages);
        outcome.app_config_writes.extend(nested.app_config_writes);
        outcome.changes.extend(nested.changes);
    };
    let fields =
        super::print_toggle::toggle_print_fff_options_with_reload(config, facts, &mut reload);
    let changes = merge_changes(
        &initial,
        config,
        outcome
            .changes
            .iter()
            .map(|change| change.key)
            .chain(fields.changes.iter().map(|change| change.key)),
    );
    ConfigChangeOutcome {
        messages: outcome.messages,
        changes,
        app_config_writes: outcome.app_config_writes,
        result: outcome.result,
        fields,
    }
}

/// One process field edit: `Tab::on_value_change` (including the `layer_height` check), then
/// `update_print_fff_config` and `toggle_print_fff_options`, sharing one answer cursor and state.
pub fn change_print_fff_config(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    opt_key: &str,
) -> ConfigChangeOutcome {
    let initial = config.clone();
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let outcome = {
        let mut session = session::Session::new(config, facts, &mut *state, answers, checkboxes);
        tab::run(&mut session, opt_key);
        update::run(&mut session);
        session.finish()
    };
    finish_combined(
        initial,
        config,
        RuleRun {
            facts,
            state,
            answers,
            checkboxes,
        },
        outcome,
    )
}

/// Opening a page/preset: `update_print_fff_config` then the field states.
pub fn open_print_fff_config(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
) -> ConfigChangeOutcome {
    let initial = config.clone();
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let outcome = update_print_fff_config(
        config,
        RuleRun {
            facts,
            state: &mut *state,
            answers,
            checkboxes,
        },
    );
    finish_combined(
        initial,
        config,
        RuleRun {
            facts,
            state,
            answers,
            checkboxes,
        },
        outcome,
    )
}

/// Field states only (`toggle_print_fff_options`).
pub fn fields_print_fff_config(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    print_fff_rules(config, facts)
}
