use std::collections::{BTreeMap, BTreeSet};

use crate::OptionValueKind;
use crate::config_rules::{
    ConfigRuleCall, ConfigRuleChange, ConfigRuleFacts, PrinterRuleInput, RuleRun,
};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;
use crate::{DynamicPrintConfig, OptionDefinition, option_definition};

use super::{ValueChangeOutcome, ValueChangeState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAnswer {
    Ok,
    Yes,
    No,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogButtons {
    Ok,
    YesNo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogChoice {
    pub answer: DialogAnswer,
    pub changes: Vec<ConfigRuleChange>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogMessage {
    pub text: String,
    pub title: String,
    pub buttons: DialogButtons,
    pub ok_label: Option<&'static str>,
    pub yes_label: Option<&'static str>,
    pub no_label: Option<&'static str>,
    pub dsa: bool,
    pub answer: DialogAnswer,
    pub checkbox: bool,
    pub changes: Vec<ConfigRuleChange>,
    pub choices: Vec<DialogChoice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppConfigWrite {
    pub key: String,
    pub value: String,
}

pub(crate) type Pair = (&'static str, String, ConfigValue);

impl DialogMessage {
    pub(crate) fn record_change(&mut self, key: &'static str, token: String) {
        if let Some(existing) = self.changes.iter_mut().find(|change| change.key == key) {
            existing.value = token;
            return;
        }
        self.changes.push(ConfigRuleChange { key, value: token });
    }
}

pub(crate) struct DialogSpec {
    pub(crate) text: String,
    pub(crate) title: &'static str,
    pub(crate) buttons: DialogButtons,
    pub(crate) ok_label: Option<&'static str>,
    pub(crate) yes_label: Option<&'static str>,
    pub(crate) no_label: Option<&'static str>,
    pub(crate) dsa: bool,
    /// Original `is_msg_dlg_already_exist` is set while `apply` runs (blocks the load_config update).
    pub(crate) apply_guard: bool,
}

pub(crate) struct DialogResponse {
    pub answer: DialogAnswer,
    pub checkbox: bool,
}

pub(crate) struct Session<'a> {
    pub config: &'a mut DynamicPrintConfig,
    pub facts: &'a ConfigRuleFacts,
    pub state: &'a mut ValueChangeState,
    initial: DynamicPrintConfig,
    answers: &'a [DialogAnswer],
    checkboxes: &'a [bool],
    answer_pos: usize,
    checkbox_pos: usize,
    pub messages: Vec<DialogMessage>,
    touched: BTreeSet<&'static str>,
    final_tokens: BTreeMap<&'static str, String>,
    pub app_config_writes: Vec<AppConfigWrite>,
    pub result: super::ValueChangeResult,
    pub dialog_guard: bool,
    pub(crate) printer_input: Option<PrinterRuleInput>,
    pub(crate) printer_calls: Vec<ConfigRuleCall>,
}

impl<'a> Session<'a> {
    pub fn new(
        config: &'a mut DynamicPrintConfig,
        facts: &'a ConfigRuleFacts,
        state: &'a mut ValueChangeState,
        answers: &'a [DialogAnswer],
        checkboxes: &'a [bool],
    ) -> Self {
        let initial = config.clone();
        Self {
            config,
            facts,
            state,
            initial,
            answers,
            checkboxes,
            answer_pos: 0,
            checkbox_pos: 0,
            messages: Vec::new(),
            touched: BTreeSet::new(),
            final_tokens: BTreeMap::new(),
            app_config_writes: Vec::new(),
            result: super::ValueChangeResult::None,
            dialog_guard: false,
            printer_input: None,
            printer_calls: Vec::new(),
        }
    }

    pub(crate) fn run_printer_update(&mut self, input: PrinterRuleInput) {
        let run = crate::config_rules::printer::update_fff_and_toggle(
            self.config,
            RuleRun {
                facts: self.facts,
                state: self.state,
                answers: self.answers.get(self.answer_pos..).unwrap_or(&[]),
                checkboxes: self.checkboxes.get(self.checkbox_pos..).unwrap_or(&[]),
            },
            &mut self.messages,
            input,
        );
        self.answer_pos += run.answers_used;
        self.checkbox_pos += run.checkboxes_used;
        self.printer_calls.extend(run.calls);
    }

    pub fn int(&self, key: &str) -> i64 {
        self.config.option(key).int()
    }

    pub fn float(&self, key: &str) -> f64 {
        self.config.option(key).float()
    }

    pub fn boolean(&self, key: &str) -> bool {
        self.config.option(key).bool()
    }

    pub fn enum_is(&self, key: &str, token: &str) -> bool {
        matches!(self.config.option(key), ConfigValue::Enum(value) if value == token)
    }

    pub fn token(&self, key: &str) -> &str {
        self.config.token(key).unwrap_or("")
    }

    pub fn abs_value(&self, key: &str) -> f64 {
        let value = self.float(key);
        if self.token(key).trim_end().ends_with('%') {
            let base = match key {
                "seam_slope_start_height" => self.abs_value("layer_height"),
                _ => 1.0,
            };
            value / 100.0 * base
        } else {
            value
        }
    }

    fn differs(&self, key: &str, token: &str, value: &ConfigValue) -> bool {
        let current = self.config.option(key);
        if current != *value {
            return true;
        }
        float_or_percent(key) && percent_flag(self.token(key)) != percent_flag(token)
    }

    pub fn planned_changes(&self, pairs: &[Pair]) -> Vec<ConfigRuleChange> {
        pairs
            .iter()
            .filter(|(key, token, value)| self.differs(key, token, value))
            .map(|(key, token, _)| ConfigRuleChange {
                key,
                value: token.clone(),
            })
            .collect()
    }

    pub fn apply_pairs(&mut self, pairs: Vec<Pair>) -> Vec<ConfigRuleChange> {
        let mut changed = Vec::new();
        for (key, token, value) in pairs {
            if !self.differs(key, &token, &value) {
                continue;
            }
            changed.push(ConfigRuleChange {
                key,
                value: token.clone(),
            });
            self.touched.insert(key);
            self.final_tokens.insert(key, token.clone());
            self.config
                .set_deserialize_strict(key, &token)
                .expect("value-change rule sets a registered option");
            if let Some(message) = self.messages.last_mut() {
                message.record_change(key, token);
            }
        }
        if !changed.is_empty() && !self.dialog_guard {
            crate::config_rules::value_change::update::run(self);
        }
        if !changed.is_empty()
            && let Some(input) = self.printer_input
        {
            self.run_printer_update(input);
        }
        changed
    }

    pub fn ask(
        &mut self,
        spec: DialogSpec,
        effects: Vec<(DialogAnswer, Vec<Pair>)>,
        forced: Option<DialogAnswer>,
    ) -> DialogResponse {
        let raw = self
            .answers
            .get(self.answer_pos)
            .copied()
            .unwrap_or(DialogAnswer::Ok);
        self.answer_pos += 1;
        let checkbox = self
            .checkboxes
            .get(self.checkbox_pos)
            .copied()
            .unwrap_or(false);
        self.checkbox_pos += 1;
        let effective = forced.unwrap_or(raw);
        let choices = effects
            .iter()
            .map(|(answer, pairs)| DialogChoice {
                answer: *answer,
                changes: self.planned_changes(pairs),
            })
            .collect();
        let pairs = effects
            .iter()
            .find(|(answer, _)| *answer == effective)
            .map(|(_, pairs)| pairs.clone())
            .unwrap_or_default();
        self.messages.push(DialogMessage {
            text: spec.text,
            title: spec.title.to_owned(),
            buttons: spec.buttons,
            ok_label: spec.ok_label,
            yes_label: spec.yes_label,
            no_label: spec.no_label,
            dsa: spec.dsa,
            answer: raw,
            checkbox,
            changes: Vec::new(),
            choices,
        });
        let previous_guard = self.dialog_guard;
        self.dialog_guard = spec.apply_guard;
        self.apply_pairs(pairs);
        self.dialog_guard = previous_guard;
        DialogResponse {
            answer: effective,
            checkbox,
        }
    }

    pub fn finish(self) -> ValueChangeOutcome {
        let changes = self
            .touched
            .iter()
            .filter_map(|key| {
                if !option_differs(&self.initial, self.config, key) {
                    return None;
                }
                self.final_tokens.get(key).map(|token| ConfigRuleChange {
                    key,
                    value: token.clone(),
                })
            })
            .collect();
        ValueChangeOutcome {
            messages: self.messages,
            changes,
            app_config_writes: self.app_config_writes,
            result: self.result,
        }
    }
}

fn percent_flag(token: &str) -> bool {
    token.trim_end().ends_with('%')
}

fn float_or_percent(key: &str) -> bool {
    option_definition(key).is_some_and(|def| def.kind == OptionValueKind::FloatOrPercent)
}

fn option_differs(before: &DynamicPrintConfig, after: &DynamicPrintConfig, key: &str) -> bool {
    if before.option(key) != after.option(key) {
        return true;
    }
    let def: &OptionDefinition = option_definition(key).expect("touched registered option");
    def.kind == OptionValueKind::FloatOrPercent
        && percent_flag(before.token(key).unwrap_or(""))
            != percent_flag(after.token(key).unwrap_or(""))
}

impl PairFactory {
    pub fn float(key: &'static str, value: f64) -> Pair {
        (
            key,
            crate::options::format_number(value),
            ConfigValue::Float(value),
        )
    }
    pub fn percent(key: &'static str, value: f64) -> Pair {
        (
            key,
            format!("{}%", crate::options::format_number(value)),
            ConfigValue::Float(value),
        )
    }
    pub fn float_or_percent(key: &'static str, value: f64, percent: bool) -> Pair {
        let number = crate::options::format_number(value);
        let token = if percent {
            format!("{number}%")
        } else {
            number
        };
        (key, token, ConfigValue::Float(value))
    }
    pub fn int(key: &'static str, value: i64) -> Pair {
        (key, value.to_string(), ConfigValue::Int(value))
    }
    pub fn bool(key: &'static str, value: bool) -> Pair {
        (
            key,
            if value { "1" } else { "0" }.to_owned(),
            ConfigValue::Bool(value),
        )
    }
    pub fn enum_token(key: &'static str, token: &'static str) -> Pair {
        (key, token.to_owned(), ConfigValue::Enum(token.to_owned()))
    }
    pub fn string(key: &'static str, token: &str) -> Pair {
        (key, token.to_owned(), ConfigValue::Text(token.to_owned()))
    }
}

pub(crate) struct PairFactory;
