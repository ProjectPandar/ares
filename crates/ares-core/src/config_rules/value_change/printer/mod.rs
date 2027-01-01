//! Printer value changes (`TabPrinter` and the printer branches of `Tab`).

mod toggle;
mod value;

use super::session::Session;
use super::{ConfigChangeOutcome, RuleRun};
use crate::DynamicPrintConfig;
use crate::config_rules::printer::printer_toggle_options;
use crate::config_rules::{ConfigRuleChange, ConfigRuleFacts};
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

fn finish(session: Session<'_>, facts: &ConfigRuleFacts) -> ConfigChangeOutcome {
    let fields = printer_toggle_options(&mut *session.config, facts);
    let outcome = session.finish();
    let mut changes: Vec<ConfigRuleChange> = outcome.changes;
    for change in fields.changes.clone() {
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

pub fn printer_update(config: &mut DynamicPrintConfig, run: RuleRun<'_>) -> ConfigChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let outcome = {
        let mut session = Session::new(config, facts, state, answers, checkboxes);
        toggle::belt_update(&mut session);
        toggle::toggle_value_changes(&mut session, facts);
        session
    };
    finish(outcome, facts)
}

pub fn printer_change(
    config: &mut DynamicPrintConfig,
    run: RuleRun<'_>,
    opt_key: &str,
) -> ConfigChangeOutcome {
    let RuleRun {
        facts,
        state,
        answers,
        checkboxes,
    } = run;
    let outcome = {
        let mut session = Session::new(config, facts, state, answers, checkboxes);
        value::on_value_change(&mut session, opt_key);
        toggle::belt_update(&mut session);
        toggle::toggle_value_changes(&mut session, facts);
        session
    };
    finish(outcome, facts)
}
