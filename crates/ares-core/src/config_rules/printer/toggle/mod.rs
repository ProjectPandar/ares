use super::{PrinterRuleInput, PrinterRulePage, value};
use crate::DynamicPrintConfig;
use crate::OptionMode;
use crate::config_rules::{
    ConfigRuleCall, ConfigRuleCallKind, ConfigRuleFacts, DialogAnswer, DialogButtons,
    DialogMessage, ValueChangeState,
};

mod basic;
mod extruder;
pub(super) mod motion;
mod multimaterial;

pub(crate) fn update_input_shaper_for_flavor(config: &mut crate::DynamicPrintConfig, flavor: &str) {
    let allowed = motion::allowed_shapers(flavor);
    let current = super::value::enum_at(config, "input_shaping_type");
    if !allowed.contains(&current.as_str()) {
        super::value::set_token(config, "input_shaping_type", allowed[0]);
    }
}

pub(super) struct Toggle<'a> {
    pub(super) config: &'a mut DynamicPrintConfig,
    pub(super) facts: &'a ConfigRuleFacts,
    state: &'a mut ValueChangeState,
    pub(super) page: PrinterRulePage,
    pub(super) calls: Vec<ConfigRuleCall>,
    pub(super) messages: &'a mut Vec<DialogMessage>,
    answers: &'a [DialogAnswer],
    checkboxes: &'a [bool],
    answer_pos: usize,
    checkbox_pos: usize,
}

impl<'a> Toggle<'a> {
    pub(crate) fn new(
        config: &'a mut DynamicPrintConfig,
        facts: &'a ConfigRuleFacts,
        state: &'a mut ValueChangeState,
        messages: &'a mut Vec<DialogMessage>,
        input: PrinterRuleInput,
        answers: &'a [DialogAnswer],
        checkboxes: &'a [bool],
    ) -> Self {
        Self {
            config,
            facts,
            state,
            page: input.page,
            calls: Vec::new(),
            messages,
            answers,
            checkboxes,
            answer_pos: 0,
            checkbox_pos: 0,
        }
    }

    pub(crate) fn run(&mut self) {
        match self.page {
            PrinterRulePage::BasicInformation => basic::run(self),
            PrinterRulePage::MachineGcode => basic::run_machine_gcode(self),
            PrinterRulePage::Multimaterial => multimaterial::run(self),
            PrinterRulePage::Extruder => extruder::run(self),
            PrinterRulePage::MotionAbility => motion::run(self),
        }
    }

    fn push(
        &mut self,
        key: &'static str,
        kind: ConfigRuleCallKind,
        enabled: bool,
        index: i32,
        reason: &'static str,
    ) {
        self.calls.push(ConfigRuleCall {
            key,
            kind,
            enabled: Some(enabled),
            index,
            reason,
            label: "",
            checked: false,
            page: self.page.token(),
        });
    }

    pub(super) fn field(
        &mut self,
        key: &'static str,
        enabled: bool,
        index: i32,
        reason: &'static str,
    ) {
        self.push(key, ConfigRuleCallKind::Field, enabled, index, reason);
    }

    pub(super) fn line(
        &mut self,
        key: &'static str,
        enabled: bool,
        index: i32,
        reason: &'static str,
    ) {
        self.push(key, ConfigRuleCallKind::Line, enabled, index, reason);
    }

    pub(super) fn bool(&self, key: &str, index: usize) -> bool {
        value::bool_at(self.config, key, index)
    }

    pub(super) fn int(&self, key: &str, index: usize) -> i64 {
        value::int_at(self.config, key, index)
    }

    pub(super) fn float(&self, key: &str, index: usize) -> f64 {
        value::float_at(self.config, key, index)
    }

    pub(super) fn enum_text(&self, key: &str) -> String {
        value::enum_at(self.config, key)
    }

    pub(super) fn enum_at_index(&self, key: &str, index: usize) -> String {
        value::enum_at_index(self.config, key, index)
    }

    pub(crate) fn used_answers(&self) -> usize {
        self.answer_pos
    }

    pub(crate) fn used_checkboxes(&self) -> usize {
        self.checkbox_pos
    }

    pub(super) fn is_bbl(&self) -> bool {
        self.facts.is_bbl_printer
    }

    pub(super) fn expert_or_above(&self) -> bool {
        self.facts.mode >= OptionMode::Expert
    }

    pub(super) fn extruder_count(&self) -> usize {
        value::extruder_count(self.config)
    }

    pub(super) fn variant_index(&self) -> usize {
        self.facts.variant_index.max(0) as usize
    }

    pub(super) fn ask_firmware(&mut self, text: &str) -> DialogAnswer {
        let answer = self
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
        self.messages.push(DialogMessage {
            text: text.to_owned(),
            title: "Firmware Retraction".to_owned(),
            buttons: DialogButtons::YesNo,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            answer,
            checkbox,
            changes: Vec::new(),
            choices: Vec::new(),
        });
        answer
    }

    pub(super) fn reload(&mut self) {
        super::apply_belt_tilt(&mut *self.config, &mut *self.state);
        self.run();
    }

    fn record_changes(&mut self, before: &DynamicPrintConfig) {
        let changes = value::final_changes(before, self.config);
        if let Some(message) = self.messages.last_mut() {
            for change in changes {
                message.record_change(change.key, change.value);
            }
        }
    }

    pub(super) fn reload_after_message(&mut self, apply: impl FnOnce(&mut DynamicPrintConfig)) {
        let before = self.config.clone();
        apply(self.config);
        self.record_changes(&before);
        self.reload();
    }

    pub(super) fn reload_silent(&mut self, apply: impl FnOnce(&mut DynamicPrintConfig)) {
        let before = self.config.clone();
        apply(self.config);
        self.record_changes(&before);
        self.reload();
    }
}
