//! Wasm boundary for the process settings rules of `ConfigManipulation` (OrcaSlicer 2.5.5).

use std::collections::BTreeMap;

use ares_core::config_rules::{
    AppConfigWrite, ConfigChangeOutcome, ConfigRuleCall, ConfigRuleCallKind, ConfigRuleChange,
    ConfigRuleFacts, ConfigRuleOutcome, ConfigRulePage, DialogAnswer, DialogButtons, DialogMessage,
    FilamentRuleFacts, PrinterRuleFacts, RuleRun, ValueChangeResult, ValueChangeState,
    change_print_fff_config, config_from_option_map, fields_print_fff_config,
    open_print_fff_config,
};
use ares_core::{DynamicPrintConfig, OptionMode};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFilament {
    filament_type: Option<String>,
    filament_soluble: Option<bool>,
    filament_is_support: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFacts {
    printer: BTreeMap<String, Value>,
    page: Option<String>,
    mode: Option<String>,
    variant_index: Option<i32>,
    is_bbl_printer: Option<bool>,
    #[serde(default)]
    filaments: Vec<RawFilament>,
    #[serde(default)]
    mixed_filaments: Vec<bool>,
    #[serde(default)]
    model_materials: Vec<String>,
    has_variable_layer: Option<bool>,
    no_warn_mixed_sublayer_variable_layer: Option<bool>,
    #[serde(default)]
    plate_filament_ids: BTreeMap<String, i64>,
}

impl RawFacts {
    fn resolve(self) -> Result<ConfigRuleFacts, String> {
        let mut printer_map = self.printer;
        let wrapping = printer_map
            .remove("support_wrapping_detection")
            .map(|value| parse_bool_value(&value))
            .transpose()?
            .unwrap_or(true);
        let rule_keys = [
            "gcode_flavor",
            "belt_printer",
            "belt_slice_rotation",
            "belt_slice_rotation_angle",
            "machine_max_junction_deviation",
            "single_extruder_multi_material",
            "wipe_tower_type",
            "enable_belt_purge_tower",
            "purge_in_prime_tower",
            "printer_structure",
            "min_layer_height",
            "max_layer_height",
            "extruder_max_nozzle_count",
        ];
        let printer_map: BTreeMap<String, Value> = printer_map
            .into_iter()
            .filter(|(key, _)| rule_keys.contains(&key.as_str()))
            .collect();
        let printer_config = config_from_option_map(&printer_map)?;
        let printer = PrinterRuleFacts::from_config(&printer_config, wrapping)?;
        Ok(ConfigRuleFacts {
            printer,
            page: match self.page.as_deref().unwrap_or("global") {
                "global" => ConfigRulePage::Global,
                "plate" => ConfigRulePage::Plate,
                "object" => ConfigRulePage::Object,
                "part" => ConfigRulePage::Part,
                "heightRange" => ConfigRulePage::HeightRange,
                other => return Err(format!("unknown rule page {other}")),
            },
            mode: match self.mode.as_deref().unwrap_or("simple") {
                "simple" => OptionMode::Simple,
                "advanced" => OptionMode::Advanced,
                "expert" => OptionMode::Expert,
                "develop" => OptionMode::Develop,
                other => return Err(format!("unknown settings mode {other}")),
            },
            variant_index: self.variant_index.unwrap_or(-1),
            is_bbl_printer: self.is_bbl_printer.unwrap_or(false),
            filaments: self
                .filaments
                .into_iter()
                .map(|filament| FilamentRuleFacts {
                    filament_type: filament.filament_type.unwrap_or_default(),
                    filament_soluble: filament.filament_soluble.unwrap_or(false),
                    filament_is_support: filament.filament_is_support.unwrap_or(false),
                })
                .collect(),
            mixed_filaments: self.mixed_filaments,
            model_materials: self.model_materials,
            has_variable_layer: self.has_variable_layer.unwrap_or(false),
            no_warn_mixed_sublayer_variable_layer: self
                .no_warn_mixed_sublayer_variable_layer
                .unwrap_or(false),
            plate_filament_ids: self.plate_filament_ids,
        })
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct RawState {
    #[serde(default)]
    support_material_overhangs_queried: bool,
    #[serde(default)]
    mixed_sublayer_warned: bool,
    #[serde(default)]
    last_sparse_infill_rotate_template_value: String,
}

impl RawState {
    fn into_state(self) -> ValueChangeState {
        ValueChangeState {
            support_material_overhangs_queried: self.support_material_overhangs_queried,
            mixed_sublayer_warned: self.mixed_sublayer_warned,
            last_sparse_infill_rotate_template_value: self.last_sparse_infill_rotate_template_value,
        }
    }

    fn from_state(state: &ValueChangeState) -> Self {
        Self {
            support_material_overhangs_queried: state.support_material_overhangs_queried,
            mixed_sublayer_warned: state.mixed_sublayer_warned,
            last_sparse_infill_rotate_template_value: state
                .last_sparse_infill_rotate_template_value
                .clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    #[serde(default)]
    call: String,
    #[serde(default)]
    config: BTreeMap<String, Value>,
    facts: RawFacts,
    #[serde(default)]
    state: RawState,
    opt_key: Option<String>,
    #[serde(default)]
    answers: Vec<String>,
    #[serde(default)]
    checkboxes: Vec<bool>,
}

fn parse_bool_value(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(value) => Ok(*value),
        Value::Number(number) => Ok(number.as_i64().unwrap_or(0) != 0),
        Value::String(text) => match text.to_ascii_lowercase().as_str() {
            "1" | "true" => Ok(true),
            "0" | "false" => Ok(false),
            other => Err(format!("unknown boolean text {other:?}")),
        },
        other => Err(format!("expected boolean, got {other}")),
    }
}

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

#[derive(Default)]
struct FieldState {
    enabled: Option<bool>,
    visible: Option<bool>,
    label: Option<String>,
    reason: Option<String>,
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
    Value::Object(map)
}

fn fold_fields(calls: &[ConfigRuleCall]) -> BTreeMap<String, FieldState> {
    let mut fields: BTreeMap<String, FieldState> = BTreeMap::new();
    for call in calls {
        let state = fields.entry(call.key.to_owned()).or_default();
        match call.kind {
            ConfigRuleCallKind::Field => {
                state.enabled = call.enabled;
                state.reason = (!call.reason.is_empty()).then(|| call.reason.to_owned());
            }
            ConfigRuleCallKind::Line => {
                state.visible = call.enabled;
                state.reason = (!call.reason.is_empty()).then(|| call.reason.to_owned());
            }
            ConfigRuleCallKind::Label => state.label = Some(call.label.to_owned()),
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
        "calls": output.calls.iter().map(|call| json!({
            "key": call.key,
            "kind": match call.kind {
                ConfigRuleCallKind::Field => "field",
                ConfigRuleCallKind::Line => "line",
                ConfigRuleCallKind::Label => "label",
            },
            "enabled": call.enabled,
            "index": call.index,
            "reason": call.reason,
            "label": call.label,
        })).collect::<Vec<_>>(),
        "fields": fields,
        "messages": output.messages.iter().map(message_json).collect::<Vec<_>>(),
        "appConfigWrites": output.app_config_writes.iter().map(app_config_json).collect::<Vec<_>>(),
        "result": result_json(&output.result),
        "state": RawState::from_state(state),
    })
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
        other => return Err(format!("unknown config rules call {other}")),
    };
    Ok(value_outcome(output, &state).to_string())
}
