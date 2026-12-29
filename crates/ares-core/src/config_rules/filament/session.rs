use crate::DynamicPrintConfig;
use crate::config_rules::value_change::{DialogAnswer, DialogButtons, DialogMessage};
use crate::config_rules::{ConfigRuleChange, ConfigRuleFacts};

use super::value;

pub(super) struct FilamentCursor<'a> {
    pub answers: &'a [DialogAnswer],
    pub checkboxes: &'a [bool],
    pub answer_pos: usize,
    pub checkbox_pos: usize,
}

impl<'a> FilamentCursor<'a> {
    pub fn new(answers: &'a [DialogAnswer], checkboxes: &'a [bool]) -> Self {
        Self {
            answers,
            checkboxes,
            answer_pos: 0,
            checkbox_pos: 0,
        }
    }

    fn answer(&mut self) -> DialogAnswer {
        let answer = self
            .answers
            .get(self.answer_pos)
            .copied()
            .unwrap_or(DialogAnswer::Ok);
        self.answer_pos += 1;
        answer
    }

    fn checkbox(&mut self) -> bool {
        let checkbox = self
            .checkboxes
            .get(self.checkbox_pos)
            .copied()
            .unwrap_or(false);
        self.checkbox_pos += 1;
        checkbox
    }
}

pub(super) struct FilamentSession<'a, 'b, 'd> {
    pub config: &'a mut DynamicPrintConfig,
    pub facts: &'a ConfigRuleFacts,
    pub cursor: &'b mut FilamentCursor<'d>,
    pub messages: Vec<DialogMessage>,
}

impl<'a, 'b, 'd> FilamentSession<'a, 'b, 'd> {
    pub fn new(
        config: &'a mut DynamicPrintConfig,
        facts: &'a ConfigRuleFacts,
        cursor: &'b mut FilamentCursor<'d>,
    ) -> Self {
        Self {
            config,
            facts,
            cursor,
            messages: Vec::new(),
        }
    }

    /// `MessageDialog(..., wxICON_WARNING | wxOK); dialog.ShowModal();` with the upstream
    /// unconditional correction after the dialog; the scripted answer is recorded verbatim.
    pub fn ask_ok(&mut self, text: String, changes: Vec<(&'static str, String)>) {
        let answer = self.cursor.answer();
        let checkbox = self.cursor.checkbox();
        let mut applied = Vec::new();
        for (key, token) in changes {
            if value::set_token(self.config, key, &token)
                && !applied
                    .iter()
                    .any(|change: &ConfigRuleChange| change.key == key)
            {
                applied.push(ConfigRuleChange { key, value: token });
            } else if let Some(existing) = applied.iter_mut().find(|change| change.key == key) {
                existing.value = token;
            }
        }
        self.messages.push(DialogMessage {
            text,
            title: String::new(),
            buttons: DialogButtons::Ok,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            answer,
            checkbox,
            changes: applied,
            choices: Vec::new(),
        });
    }
}
