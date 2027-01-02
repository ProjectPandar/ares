//! Printer value changes (`TabPrinter` and the printer branches of `Tab`).

mod toggle;
mod value;

use super::session::Session;
use super::{ConfigChangeOutcome, RuleRun};
use crate::DynamicPrintConfig;
use crate::config_rules::PrinterRulePage;
use crate::config_rules::printer::{
    PrinterRuleInput, extruder_page_data_index, field_calls, printer_preset_loaded,
    set_num_extruders,
};
use crate::config_rules::{ConfigRuleChange, ConfigRuleFacts, ConfigRuleOutcome};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;

pub(super) fn apply_raw(session: &mut Session<'_>, key: &'static str, token: &str) -> bool {
    let mut tmp = session.config.clone();
    if tmp.set_deserialize_strict(key, token).is_err() {
        return false;
    }
    let value = tmp.option(key);
    session.dialog_guard = true;
    let changed = !session
        .apply_pairs(vec![(key, token.to_owned(), value)])
        .is_empty();
    session.dialog_guard = false;
    changed
}

pub(super) fn apply_bool(session: &mut Session<'_>, key: &'static str, value: bool) -> bool {
    apply_raw(session, key, if value { "1" } else { "0" })
}

pub(super) fn apply_float(session: &mut Session<'_>, key: &'static str, value: f64) -> bool {
    apply_raw(session, key, &crate::options::format_number(value))
}

pub(super) fn apply_floats(session: &mut Session<'_>, key: &'static str, values: &[f64]) -> bool {
    let json = serde_json::to_string(values).expect("floats JSON");
    match crate::options::encode_config_value_by_key(key, &json) {
        Ok(token) => apply_raw(session, key, &token),
        Err(_) => false,
    }
}

pub(super) fn apply_strings(
    session: &mut Session<'_>,
    key: &'static str,
    values: &[String],
) -> bool {
    let json = serde_json::to_string(values).expect("strings JSON");
    match crate::options::encode_config_value_by_key(key, &json) {
        Ok(token) => apply_raw(session, key, &token),
        Err(_) => false,
    }
}

pub(super) fn float_at(session: &Session<'_>, key: &str, index: usize) -> f64 {
    match session.config.option(key) {
        ConfigValue::Floats(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(0.0),
        other => panic!("{key} is not a float vector: {other:?}"),
    }
}

pub(super) fn bool_at(session: &Session<'_>, key: &str, index: usize) -> bool {
    match session.config.option(key) {
        ConfigValue::Bools(values) => values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(false),
        other => panic!("{key} is not a bool vector: {other:?}"),
    }
}

pub(super) fn strings(session: &Session<'_>, key: &str) -> Vec<String> {
    match session.config.option(key) {
        ConfigValue::Strings(values) => values,
        _ => Vec::new(),
    }
}

pub(super) fn extruder_count(session: &Session<'_>) -> usize {
    match session.config.option("nozzle_diameter") {
        ConfigValue::Floats(values) => values.len(),
        _ => 1,
    }
    .max(1)
}

fn pages(page: PrinterRulePage) -> Vec<PrinterRulePage> {
    if page == PrinterRulePage::Other {
        PrinterRulePage::all().to_vec()
    } else {
        vec![page]
    }
}

fn finish_change(
    mut session: Session<'_>,
    facts: &ConfigRuleFacts,
    page: PrinterRulePage,
) -> ConfigChangeOutcome {
    let mut fields = ConfigRuleOutcome {
        calls: Vec::new(),
        changes: Vec::new(),
    };
    for current in pages(page) {
        toggle::before_fields(&mut session, current);
        let field_run = field_calls(&mut *session.config, facts, current);
        fields.calls.extend(field_run.calls);
        fields.changes.extend(field_run.changes);
        toggle::after_fields(&mut session, facts, current);
    }
    let outcome = session.finish();
    let mut changes: Vec<ConfigRuleChange> = outcome.changes;
    for change in std::mem::take(&mut fields.changes) {
        if !changes.iter().any(|existing| existing.key == change.key) {
            changes.push(change);
        }
    }
    ConfigChangeOutcome {
        messages: outcome.messages,
        changes,
        app_config_writes: outcome.app_config_writes,
        result: outcome.result,
        fields,
    }
}

pub fn printer_toggle_options(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    input: PrinterRuleInput,
    answers: &[super::DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let mut state = super::ValueChangeState::default();
    let session = Session::new(config, facts, &mut state, answers, checkboxes);
    finish_change(session, facts, input.page)
}

pub fn printer_update(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    input: PrinterRuleInput,
    preset_loaded: bool,
) -> ConfigChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    if preset_loaded {
        printer_preset_loaded(config, state);
    }
    let session = {
        let mut session = Session::new(config, facts, state, answers, checkboxes);
        toggle::belt_update(&mut session);
        session
    };
    finish_change(session, facts, input.page)
}

pub fn printer_change(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    input: PrinterRuleInput,
    opt_key: &str,
) -> ConfigChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let initial = config.clone();
    let session = {
        let mut session = Session::new(config, facts, state, answers, checkboxes);
        let key = match opt_key.split_once('#') {
            Some((pure, suffix))
                if suffix == "0" && extruder_page_data_index(opt_key, facts, input).is_some() =>
            {
                let index = extruder_page_data_index(opt_key, facts, input).unwrap();
                format!("{pure}#{index}")
            }
            _ => opt_key.to_owned(),
        };
        value::on_value_change(&mut session, &key);
        super::tab::run(&mut session, &key);
        toggle::belt_update(&mut session);
        session
    };
    let mut outcome = finish_change(session, facts, input.page);
    let mut changes = final_changes(&initial, config);
    for change in outcome.changes {
        if !changes.iter().any(|existing| existing.key == change.key) {
            changes.push(change);
        }
    }
    outcome.changes = changes;
    outcome
}

pub fn printer_extruder_count(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    input: PrinterRuleInput,
    count: usize,
) -> ConfigChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let current = match config.option("nozzle_diameter") {
        ConfigValue::Floats(values) => values.len().max(1),
        _ => 1,
    };
    if current == count {
        return ConfigChangeOutcome::default();
    }
    let initial = config.clone();
    set_num_extruders(config, count);
    let session = {
        let mut session = Session::new(config, facts, state, answers, checkboxes);
        toggle::belt_update(&mut session);
        session
    };
    let mut outcome = finish_change(session, facts, input.page);
    let mut changes = final_changes(&initial, config);
    for change in outcome.changes {
        if !changes.iter().any(|existing| existing.key == change.key) {
            changes.push(change);
        }
    }
    outcome.changes = changes;
    outcome
}

fn final_changes(
    initial: &DynamicPrintConfig,
    config: &DynamicPrintConfig,
) -> Vec<ConfigRuleChange> {
    let mut changes = Vec::new();
    for def in crate::option_definitions() {
        let key = def.key;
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
