use super::ConfigRuleFacts;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;
use crate::{BeltRotationAxis, DynamicPrintConfig, GCodeFlavor};

mod extrusion;
mod finishing;
mod infill;
mod skirt_brim;
mod speeds;
mod support;
mod tower;

pub(crate) type ReloadCallback<'a> = &'a mut dyn FnMut(&mut DynamicPrintConfig, &ConfigRuleFacts);

/// `ConfigManipulation::toggle_print_fff_options` state and call recorder.
pub(super) struct Toggle<'a> {
    pub(super) config: &'a mut DynamicPrintConfig,
    pub(super) facts: &'a ConfigRuleFacts,
    pub(super) calls: Vec<ConfigRuleCall>,
    pub(super) changes: Vec<ConfigRuleChange>,
    pub(super) reload: Option<ReloadCallback<'a>>,
    pub(super) page: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigRuleCallKind {
    Field,
    Line,
    Label,
    Override,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigRuleCall {
    pub key: &'static str,
    pub kind: ConfigRuleCallKind,
    pub enabled: Option<bool>,
    pub index: i32,
    pub reason: &'static str,
    pub label: &'static str,
    pub checked: bool,
    pub values: Vec<String>,
    /// Printer page of the call; empty for process/filament pages whose key is unique.
    pub page: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigRuleChange {
    pub key: &'static str,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigRuleOutcome {
    pub calls: Vec<ConfigRuleCall>,
    pub changes: Vec<ConfigRuleChange>,
}

pub(super) fn toggle_print_fff_options(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    let mut state = super::ValueChangeState::default();
    toggle_print_fff_options_with_reload(config, facts, &mut |config, facts| {
        // Refreshing the toggle view is the only goal here; update's dialogs belong to update_print_fff_config.
        let _ = super::update_print_fff_config(
            config,
            super::RuleRun {
                facts,
                state: &mut state,
                answers: &[],
                checkboxes: &[],
            },
        );
    })
}

pub(crate) fn toggle_print_fff_options_with_reload(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    reload: &mut dyn FnMut(&mut DynamicPrintConfig, &ConfigRuleFacts),
) -> ConfigRuleOutcome {
    let initial = config.clone();
    let (calls, mut changes) = {
        let mut toggle = Toggle {
            config,
            facts,
            calls: Vec::new(),
            changes: Vec::new(),
            reload: Some(reload),
            page: "",
        };
        extrusion::run(&mut toggle);
        infill::run(&mut toggle);
        speeds::run(&mut toggle);
        skirt_brim::run(&mut toggle);
        support::run(&mut toggle);
        tower::run(&mut toggle);
        finishing::run(&mut toggle);
        (toggle.calls, toggle.changes)
    };
    let mut touched: Vec<&'static str> = changes.iter().map(|change| change.key).collect();
    // The reload callback may have changed other options; report the whole final diff.
    for def in crate::option_definitions() {
        let key = def.key;
        if initial.token(key) != config.token(key) && !touched.contains(&key) {
            touched.push(key);
        }
    }
    changes = touched
        .into_iter()
        .filter_map(|key| {
            if initial.token(key) != config.token(key)
                && let Some(value) = config.token(key)
            {
                Some(ConfigRuleChange {
                    key,
                    value: value.to_owned(),
                })
            } else {
                None
            }
        })
        .collect();
    ConfigRuleOutcome { calls, changes }
}

impl Toggle<'_> {
    pub(super) fn field(
        &mut self,
        key: &'static str,
        enabled: bool,
        index: i32,
        reason: &'static str,
    ) {
        self.calls.push(ConfigRuleCall {
            key,
            kind: ConfigRuleCallKind::Field,
            enabled: Some(enabled),
            index,
            reason,
            label: "",
            checked: false,
            values: Vec::new(),
            page: self.page,
        });
    }

    pub(super) fn line(
        &mut self,
        key: &'static str,
        enabled: bool,
        index: i32,
        reason: &'static str,
    ) {
        self.calls.push(ConfigRuleCall {
            key,
            kind: ConfigRuleCallKind::Line,
            enabled: Some(enabled),
            index,
            reason,
            label: "",
            checked: false,
            values: Vec::new(),
            page: self.page,
        });
    }

    pub(super) fn values(&mut self, key: &'static str, values: Vec<String>) {
        if let Some(call) = self.calls.iter_mut().rev().find(|call| call.key == key) {
            call.values = values;
        }
    }

    pub(super) fn label(&mut self, key: &'static str, label: &'static str, index: i32) {
        self.calls.push(ConfigRuleCall {
            key,
            kind: ConfigRuleCallKind::Label,
            enabled: None,
            index,
            reason: "",
            label,
            checked: false,
            values: Vec::new(),
            page: self.page,
        });
    }

    pub(super) fn int(&self, key: &str) -> i64 {
        self.config.option(key).int()
    }

    pub(super) fn float(&self, key: &str) -> f64 {
        self.config.option(key).float()
    }

    pub(super) fn boolean(&self, key: &str) -> bool {
        self.config.option(key).bool()
    }

    pub(super) fn text(&self, key: &str) -> String {
        self.config.option(key).text().to_owned()
    }

    pub(super) fn token(&self, key: &str) -> &str {
        self.config.token(key).unwrap_or("")
    }

    pub(super) fn enum_is(&self, key: &str, value: &str) -> bool {
        matches!(self.config.option(key), ConfigValue::Enum(found) if found == value)
    }

    pub(super) fn float_at(&self, key: &str, index: i32) -> f64 {
        match self.config.option(key) {
            ConfigValue::Floats(values) => values
                .get(index as usize)
                .or_else(|| values.first())
                .copied()
                .unwrap_or(0.0),
            other => panic!("{key} is not a float vector: {other:?}"),
        }
    }

    pub(super) fn bool_at(&self, key: &str, index: i32) -> bool {
        match self.config.option(key) {
            ConfigValue::Bools(values) => values
                .get(index as usize)
                .or_else(|| values.first())
                .copied()
                .unwrap_or(false),
            other => panic!("{key} is not a bool vector: {other:?}"),
        }
    }

    pub(super) fn set_if_changed(&mut self, key: &'static str, token: &str, value: ConfigValue) {
        if self.config.option(key) == value {
            return;
        }
        self.changes.push(ConfigRuleChange {
            key,
            value: token.to_owned(),
        });
        self.config
            .set_deserialize_strict(key, token)
            .expect("rule normalizes a registered option");
        if let Some(reload) = self.reload.as_deref_mut() {
            reload(&mut *self.config, self.facts);
        }
    }

    pub(super) fn is_belt_printer(&self) -> bool {
        self.facts.printer.belt_printer
    }

    pub(super) fn is_belt_tilted(&self) -> bool {
        let printer = &self.facts.printer;
        let tilt = printer.belt_slice_rotation_angle.abs();
        printer.belt_printer
            && matches!(
                printer.belt_slice_rotation,
                BeltRotationAxis::X | BeltRotationAxis::Y
            )
            && (1.0..=85.0).contains(&tilt)
    }

    pub(super) fn is_marlin_firmware(&self) -> bool {
        self.facts.printer.gcode_flavor == GCodeFlavor::MarlinFirmware
    }

    pub(super) fn is_klipper(&self) -> bool {
        self.facts.printer.gcode_flavor == GCodeFlavor::Klipper
    }

    pub(super) fn have_perimeters(&self) -> bool {
        self.int("wall_loops") > 0
    }

    pub(super) fn have_infill(&self) -> bool {
        self.float("sparse_infill_density") > 0.0
    }

    pub(super) fn has_spiral_vase(&self) -> bool {
        self.boolean("spiral_mode")
    }

    pub(super) fn variant_index(&self) -> i32 {
        self.facts.variant_index
    }
}
