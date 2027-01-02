//! Wasm boundary for the process settings rules of `ConfigManipulation` (OrcaSlicer 2.5.5).

use std::collections::BTreeMap;

use ares_core::DynamicPrintConfig;
use ares_core::config_rules::{
    AppConfigWrite, ConfigChangeOutcome, ConfigRuleCall, ConfigRuleCallKind, ConfigRuleChange,
    ConfigRuleOutcome, DialogAnswer, DialogButtons, DialogMessage, PRINTER_RULE_KEYS,
    PrinterRuleInput, PrinterRulePage, RuleRun, ValueChangeResult, ValueChangeState,
    change_print_fff_config, config_from_option_map, fields_print_fff_config, filament_change,
    filament_toggle_options, filament_update, open_print_fff_config,
    plate_filament_selector_defaults, printer_change, printer_extruder_count,
    printer_toggle_options, printer_update,
};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

mod request;

use request::{RawState, Request};
fn parse_answer(value: &str) -> Result<DialogAnswer, String> {
    match value {
        "ok" => Ok(DialogAnswer::Ok),
        "yes" => Ok(DialogAnswer::Yes),
        "no" => Ok(DialogAnswer::No),
        "cancel" => Ok(DialogAnswer::Cancel),
        other => Err(format!("unknown dialog answer {other}")),
    }
}

fn answer_name(answer: DialogAnswer) -> &'static str {
    match answer {
        DialogAnswer::Ok => "ok",
        DialogAnswer::Yes => "yes",
        DialogAnswer::No => "no",
        DialogAnswer::Cancel => "cancel",
    }
}

fn change_json(change: &ConfigRuleChange) -> Value {
    json!({"key": change.key, "value": change.value})
}

fn message_json(message: &DialogMessage) -> Value {
    json!({
        "text": message.text,
        "title": message.title,
        "buttons": match message.buttons { DialogButtons::Ok => "ok", DialogButtons::YesNo => "yesNo" },
        "okLabel": message.ok_label,
        "yesLabel": message.yes_label,
        "noLabel": message.no_label,
        "dsa": message.dsa,
        "answer": answer_name(message.answer),
        "checkbox": message.checkbox,
        "changes": message.changes.iter().map(change_json).collect::<Vec<_>>(),
        "choices": message.choices.iter().map(|choice| json!({
            "answer": answer_name(choice.answer),
            "changes": choice.changes.iter().map(change_json).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn app_config_json(write: &AppConfigWrite) -> Value {
    json!({"key": write.key, "value": write.value})
}

fn result_json(result: &ValueChangeResult) -> Value {
    match result {
        ValueChangeResult::None => Value::Null,
        ValueChangeResult::LayerHeight(adjusted) => {
            json!({"kind": "layerHeight", "adjusted": adjusted})
        }
        ValueChangeResult::SpiralAnswer(answer) => {
            json!({"kind": "spiralAnswer", "answer": answer_name(*answer)})
        }
    }
}

fn printer_input(
    page: Option<&str>,
    auto_calculate_flush: bool,
    active_extruder: Option<i32>,
) -> Result<PrinterRuleInput, String> {
    let page = page
        .map(|token| {
            PrinterRulePage::parse(token).ok_or_else(|| format!("unknown printer page {token}"))
        })
        .transpose()?
        .unwrap_or_default();
    Ok(PrinterRuleInput {
        page,
        auto_calculate_flush,
        active_extruder: active_extruder.unwrap_or(0),
    })
}

#[derive(Default)]
struct FieldState {
    enabled: Option<bool>,
    visible: Option<bool>,
    label: Option<String>,
    reason: Option<String>,
    values: Option<Vec<String>>,
}

fn field_json(state: FieldState) -> Value {
    let mut map = Map::new();
    if let Some(enabled) = state.enabled {
        map.insert("enabled".to_owned(), Value::Bool(enabled));
    }
    if let Some(visible) = state.visible {
        map.insert("visible".to_owned(), Value::Bool(visible));
    }
    if let Some(label) = state.label {
        map.insert("label".to_owned(), Value::String(label));
    }
    if let Some(reason) = state.reason {
        map.insert("reason".to_owned(), Value::String(reason));
    }
    if let Some(values) = state.values {
        map.insert("values".to_owned(), json!(values));
    }
    Value::Object(map)
}

fn fold_fields(calls: &[ConfigRuleCall]) -> BTreeMap<String, FieldState> {
    let mut fields: BTreeMap<String, FieldState> = BTreeMap::new();
    for call in calls {
        if call.kind == ConfigRuleCallKind::Override {
            continue;
        }
        let state = fields.entry(call.key.to_owned()).or_default();
        match call.kind {
            ConfigRuleCallKind::Field => {
                state.enabled = call.enabled;
                state.reason = (!call.reason.is_empty()).then(|| call.reason.to_owned());
                if !call.values.is_empty() {
                    state.values = Some(call.values.clone());
                }
            }
            ConfigRuleCallKind::Line => {
                state.visible = call.enabled;
                state.reason = (!call.reason.is_empty()).then(|| call.reason.to_owned());
                if !call.values.is_empty() {
                    state.values = Some(call.values.clone());
                }
            }
            ConfigRuleCallKind::Label => state.label = Some(call.label.to_owned()),
            ConfigRuleCallKind::Override => {}
        }
    }
    fields
}

struct Output {
    messages: Vec<DialogMessage>,
    changes: Vec<ConfigRuleChange>,
    app_config_writes: Vec<AppConfigWrite>,
    result: ValueChangeResult,
    calls: Vec<ConfigRuleCall>,
}

impl From<ConfigChangeOutcome> for Output {
    fn from(outcome: ConfigChangeOutcome) -> Self {
        Self {
            messages: outcome.messages,
            changes: outcome.changes,
            app_config_writes: outcome.app_config_writes,
            result: outcome.result,
            calls: outcome.fields.calls,
        }
    }
}

impl From<ConfigRuleOutcome> for Output {
    fn from(outcome: ConfigRuleOutcome) -> Self {
        Self {
            messages: Vec::new(),
            changes: outcome.changes,
            app_config_writes: Vec::new(),
            result: ValueChangeResult::None,
            calls: outcome.calls,
        }
    }
}

fn value_outcome(output: Output, state: &ValueChangeState) -> Value {
    let fields: Map<String, Value> = fold_fields(&output.calls)
        .into_iter()
        .map(|(key, state)| (key, field_json(state)))
        .collect();
    json!({
        "changes": output.changes.iter().map(change_json).collect::<Vec<_>>(),
        "calls": output.calls.iter().map(|call| {
            let mut value = json!({
                "key": call.key,
                "kind": match call.kind {
                    ConfigRuleCallKind::Field => "field",
                    ConfigRuleCallKind::Line => "line",
                    ConfigRuleCallKind::Label => "label",
                    ConfigRuleCallKind::Override => "override",
                },
                "enabled": call.enabled,
                "index": call.index,
                "reason": call.reason,
                "label": call.label,
                "page": call.page,
            });
            if call.kind == ConfigRuleCallKind::Override {
                value["checked"] = json!(call.checked);
            }
            value
        }).collect::<Vec<_>>(),
        "fields": fields,
        "messages": output.messages.iter().map(message_json).collect::<Vec<_>>(),
        "appConfigWrites": output.app_config_writes.iter().map(app_config_json).collect::<Vec<_>>(),
        "result": result_json(&output.result),
        "state": RawState::from_state(state),
    })
}

/// The printer option keys the configuration rules and the printer panel read.
#[wasm_bindgen(js_name = configRulePrinterKeys)]
pub fn config_rule_printer_keys() -> String {
    serde_json::to_string(PRINTER_RULE_KEYS).expect("printer rule keys serialize")
}

/// The nine plate filament selectors with their full-config defaults.
#[wasm_bindgen(js_name = configRulePlateFilamentSelectors)]
pub fn config_rule_plate_filament_selectors() -> String {
    serde_json::to_string(
        &plate_filament_selector_defaults()
            .into_iter()
            .map(|(key, default)| serde_json::json!({ "key": key, "defaultValue": default }))
            .collect::<Vec<_>>(),
    )
    .expect("plate filament selectors serialize")
}

/// Evaluates the process field rules and the change outcome in one call.
#[wasm_bindgen(js_name = configRules)]
pub fn config_rules(request_json: &str) -> Result<String, JsValue> {
    config_rules_text(request_json).map_err(|error| JsValue::from_str(&error))
}

pub fn config_rules_text(request_json: &str) -> Result<String, String> {
    let request: Request = serde_json::from_str(request_json)
        .map_err(|error| format!("invalid config rules request: {error}"))?;
    let facts = request.facts.resolve()?;
    let answers: Vec<DialogAnswer> = request
        .answers
        .iter()
        .map(|answer| parse_answer(answer))
        .collect::<Result<_, _>>()?;
    let mut config_values = request.config;
    config_values.remove("support_wrapping_detection");
    let mut config: DynamicPrintConfig = config_from_option_map(&config_values)?;
    let mut state = request.state.into_state();
    let output: Output = match request.call.as_str() {
        "fields" => fields_print_fff_config(&mut config, &facts).into(),
        "open" => open_print_fff_config(
            &mut config,
            RuleRun {
                facts: &facts,
                state: &mut state,
                answers: &answers,
                checkboxes: &request.checkboxes,
            },
        )
        .into(),
        "change" => {
            let opt_key = request
                .opt_key
                .as_deref()
                .ok_or_else(|| "change evaluation requires optKey".to_owned())?;
            change_print_fff_config(
                &mut config,
                RuleRun {
                    facts: &facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes: &request.checkboxes,
                },
                opt_key,
            )
            .into()
        }
        "filament_toggle" => filament_toggle_options(&mut config, &facts).into(),
        "filament_update" => {
            filament_update(&mut config, &facts, &answers, &request.checkboxes).into()
        }
        "filament_change" => {
            let opt_key = request
                .opt_key
                .as_deref()
                .ok_or_else(|| "filament change evaluation requires optKey".to_owned())?;
            filament_change(&mut config, &facts, opt_key, &answers, &request.checkboxes).into()
        }
        "printer_toggle" => {
            let input = printer_input(
                request.printer_page.as_deref(),
                request.auto_calculate_flush.unwrap_or(false),
                request.active_extruder,
            )?;
            printer_toggle_options(&mut config, &facts, input, &answers, &request.checkboxes).into()
        }
        "printer_change" => {
            let opt_key = request
                .opt_key
                .as_deref()
                .ok_or_else(|| "printer change evaluation requires optKey".to_owned())?;
            let input = printer_input(
                request.printer_page.as_deref(),
                request.auto_calculate_flush.unwrap_or(false),
                request.active_extruder,
            )?;
            printer_change(
                &mut config,
                RuleRun {
                    facts: &facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes: &request.checkboxes,
                },
                input,
                opt_key,
            )
            .into()
        }
        "printer_extruder_count" => {
            let count = request.extruder_count.ok_or_else(|| {
                "printer extruder count evaluation requires extruderCount".to_owned()
            })?;
            let input = printer_input(
                request.printer_page.as_deref(),
                request.auto_calculate_flush.unwrap_or(false),
                request.active_extruder,
            )?;
            printer_extruder_count(
                &mut config,
                RuleRun {
                    facts: &facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes: &request.checkboxes,
                },
                input,
                count,
            )
            .into()
        }
        "printer_update" => {
            let input = printer_input(
                request.printer_page.as_deref(),
                request.auto_calculate_flush.unwrap_or(false),
                request.active_extruder,
            )?;
            printer_update(
                &mut config,
                RuleRun {
                    facts: &facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes: &request.checkboxes,
                },
                input,
                request.preset_loaded.unwrap_or(false),
            )
            .into()
        }
        other => return Err(format!("unknown config rules call {other}")),
    };
    Ok(value_outcome(output, &state).to_string())
}
