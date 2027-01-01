use std::collections::BTreeMap;

use ares_core::config_rules::{
    ConfigChangeOutcome, ConfigRuleCall, ConfigRuleCallKind, ConfigRuleOutcome, DialogAnswer,
    DialogButtons, ValueChangeOutcome, ValueChangeResult,
};
use serde_json::Value;

fn answer_token(answer: DialogAnswer) -> &'static str {
    match answer {
        DialogAnswer::Ok => "ok",
        DialogAnswer::Yes => "yes",
        DialogAnswer::No => "no",
        DialogAnswer::Cancel => "cancel",
    }
}

pub(super) enum Outcome {
    Toggle(ConfigRuleOutcome),
    PrinterToggle(ConfigRuleOutcome),
    PrinterValue(ConfigChangeOutcome),
    Value(ValueChangeOutcome),
    Change(ConfigChangeOutcome),
}

fn compare_changes(
    rust: &[ares_core::config_rules::ConfigRuleChange],
    probe: &Value,
    what: &str,
) -> Result<(), String> {
    let mut rust_changes = BTreeMap::new();
    for change in rust {
        rust_changes.insert(change.key, change.value.as_str());
    }
    let probe_changes = probe.as_object().ok_or_else(|| format!("{what}: no map"))?;
    if probe_changes.len() != rust_changes.len() {
        return Err(format!(
            "{what}: probe {:?} vs rust {:?}",
            probe_changes, rust_changes
        ));
    }
    for (key, value) in &rust_changes {
        if probe_changes.get(*key).and_then(Value::as_str) != Some(*value) {
            return Err(format!(
                "{what} {key}: probe {:?} vs rust {value:?}",
                probe_changes.get(*key)
            ));
        }
    }
    Ok(())
}

fn compare_calls(calls: &[ConfigRuleCall], probe: &Value) -> Result<(), String> {
    let probe_calls = probe["calls"]
        .as_array()
        .ok_or_else(|| "probe result has no calls array".to_owned())?;
    if probe_calls.len() != calls.len() {
        return Err(format!(
            "call count: probe {} vs rust {}",
            probe_calls.len(),
            calls.len()
        ));
    }
    for (index, (expected, actual)) in calls.iter().zip(probe_calls).enumerate() {
        let kind = match expected.kind {
            ConfigRuleCallKind::Field => "field",
            ConfigRuleCallKind::Line => "line",
            ConfigRuleCallKind::Label => "label",
            ConfigRuleCallKind::Override => "override",
        };
        if actual["call"] != kind
            || actual["key"] != expected.key
            || actual["index"].as_i64() != Some(expected.index as i64)
        {
            return Err(format!(
                "call {index}: probe {} vs rust key={} kind={} index={}",
                actual, expected.key, kind, expected.index
            ));
        }
        if expected.kind == ConfigRuleCallKind::Label {
            if actual["label"] != expected.label {
                return Err(format!(
                    "call {index} label: probe {} vs rust {}",
                    actual["label"], expected.label
                ));
            }
        } else if expected.kind == ConfigRuleCallKind::Override {
            if actual["enabled"].as_bool() != expected.enabled
                || actual["checked"].as_bool() != Some(expected.checked)
            {
                return Err(format!(
                    "call {index} override {}: probe {} vs rust enabled={:?} checked={}",
                    expected.key, actual, expected.enabled, expected.checked
                ));
            }
        } else if actual["enabled"].as_bool() != expected.enabled
            || actual["reason"] != expected.reason
        {
            return Err(format!(
                "call {index} ({kind} {}): probe enabled={} reason={} vs rust enabled={:?} reason={:?}",
                expected.key,
                actual["enabled"],
                actual["reason"],
                expected.enabled,
                expected.reason
            ));
        }
    }
    Ok(())
}

fn compare_toggle(outcome: &ConfigRuleOutcome, probe: &Value) -> Result<(), String> {
    compare_calls(&outcome.calls, probe)?;
    compare_changes(&outcome.changes, &probe["changed"], "changed")?;
    if !probe["changed_app_config"]
        .as_object()
        .is_some_and(|map| map.is_empty())
    {
        return Err(format!(
            "unexpected app_config changes: {}",
            probe["changed_app_config"]
        ));
    }
    Ok(())
}

fn compare_value_inner(
    outcome: &ValueChangeOutcome,
    probe: &Value,
    check_calls: bool,
) -> Result<(), String> {
    if check_calls && probe["calls"].as_array().map_or(0, Vec::len) != 0 {
        return Err(format!("unexpected toggle calls: {}", probe["calls"]));
    }
    let probe_messages = probe["messages"]
        .as_array()
        .ok_or_else(|| "probe result has no messages array".to_owned())?;
    if probe_messages.len() != outcome.messages.len() {
        return Err(format!(
            "message count: probe {} vs rust {}",
            probe_messages.len(),
            outcome.messages.len()
        ));
    }
    for (index, (rust_msg, probe_msg)) in outcome.messages.iter().zip(probe_messages).enumerate() {
        let buttons = match rust_msg.buttons {
            DialogButtons::Ok => "ok",
            DialogButtons::YesNo => "yesno",
        };
        let checks = [
            (
                "text",
                probe_msg["text"].as_str() == Some(rust_msg.text.as_str()),
            ),
            (
                "title",
                probe_msg["title"].as_str() == Some(rust_msg.title.as_str()),
            ),
            ("buttons", probe_msg["buttons"].as_str() == Some(buttons)),
            (
                "answer",
                probe_msg["answer"].as_str() == Some(answer_token(rust_msg.answer)),
            ),
            (
                "ok_label",
                probe_msg["ok_label"].as_str() == Some(rust_msg.ok_label.unwrap_or("")),
            ),
            (
                "yes_label",
                probe_msg["yes_label"].as_str() == Some(rust_msg.yes_label.unwrap_or("")),
            ),
            (
                "no_label",
                probe_msg["no_label"].as_str() == Some(rust_msg.no_label.unwrap_or("")),
            ),
            ("dsa", probe_msg["dsa"].as_bool() == Some(rust_msg.dsa)),
            (
                "checkbox",
                probe_msg["checkbox"].as_bool() == Some(rust_msg.checkbox),
            ),
        ];
        if let Some((field, _)) = checks.iter().find(|(_, ok)| !ok) {
            return Err(format!(
                "message {index} {field}: probe {} vs rust {}",
                probe_msg, rust_msg.text
            ));
        }
        compare_changes(
            &rust_msg.changes,
            &probe_msg["changes"],
            &format!("message {index} changes"),
        )?;
    }
    compare_changes(&outcome.changes, &probe["changed"], "changed")?;
    let mut rust_app = BTreeMap::new();
    for write in &outcome.app_config_writes {
        rust_app.insert(write.key.as_str(), write.value.as_str());
    }
    let probe_app = probe["changed_app_config"]
        .as_object()
        .ok_or_else(|| "probe result has no changed_app_config".to_owned())?;
    if probe_app.len() != rust_app.len()
        || rust_app
            .iter()
            .any(|(key, value)| probe_app.get(*key).and_then(Value::as_str) != Some(*value))
    {
        return Err(format!(
            "app_config: probe {:?} vs rust {:?}",
            probe_app, rust_app
        ));
    }
    let expected_result = probe["events"]
        .as_array()
        .and_then(|events| events.iter().find(|event| event["kind"] == "result"));
    match (&outcome.result, expected_result) {
        (ValueChangeResult::None, None) => {}
        (ValueChangeResult::LayerHeight(value), Some(event))
            if event["bool"].as_bool() == Some(*value) => {}
        (ValueChangeResult::SpiralAnswer(answer), Some(event))
            if event["answer"].as_str() == Some(answer_token(*answer)) => {}
        _other => {
            return Err(format!(
                "result: probe {:?} vs rust {:?}",
                expected_result, outcome.result
            ));
        }
    }
    Ok(())
}

fn compare_value(outcome: &ValueChangeOutcome, probe: &Value) -> Result<(), String> {
    compare_value_inner(outcome, probe, true)
}

fn compare_change(outcome: &ConfigChangeOutcome, probe: &Value) -> Result<(), String> {
    compare_calls(&outcome.fields.calls, probe)?;
    let value = ValueChangeOutcome {
        messages: outcome.messages.clone(),
        changes: outcome.changes.clone(),
        app_config_writes: outcome.app_config_writes.clone(),
        result: outcome.result.clone(),
    };
    compare_value_inner(&value, probe, false)
}

pub(super) fn compare(probe: &Value, outcome: &Outcome) -> Result<(), String> {
    if let Some(error) = probe.get("error") {
        return Err(format!("probe error: {error}"));
    }
    match outcome {
        Outcome::Toggle(outcome) => compare_toggle(outcome, probe),
        Outcome::PrinterToggle(outcome) => compare_calls(&outcome.calls, probe),
        Outcome::PrinterValue(outcome) => {
            let value = ValueChangeOutcome {
                messages: outcome.messages.clone(),
                changes: outcome.changes.clone(),
                app_config_writes: outcome.app_config_writes.clone(),
                result: outcome.result.clone(),
            };
            compare_value_inner(&value, probe, false)
        }
        Outcome::Value(outcome) => compare_value(outcome, probe),
        Outcome::Change(outcome) => compare_change(outcome, probe),
    }
}
