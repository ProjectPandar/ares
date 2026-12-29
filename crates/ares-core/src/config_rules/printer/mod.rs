//! `TabPrinter::toggle_options`, `update`/`update_fff`, extruder-count flows and the printer
//! branches of `Tab::on_value_change` (`Tab.cpp:2113-2670`, `5910-5940`, `6478-7255`).

mod toggle;
mod value;
mod value_change;

use crate::DynamicPrintConfig;
use crate::config_rules::{ConfigChangeOutcome, ConfigRuleFacts, DialogAnswer};

pub use value_change::printer_change;

/// Active printer settings page; `toggle_option` only affects the active page, `toggle_line`
/// hides its line on every page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrinterRulePage {
    BasicInformation,
    MachineGcode,
    Multimaterial,
    Extruder,
    MotionAbility,
}

impl PrinterRulePage {
    pub const fn token(self) -> &'static str {
        match self {
            Self::BasicInformation => "basic_information",
            Self::MachineGcode => "machine_gcode",
            Self::Multimaterial => "multimaterial",
            Self::Extruder => "extruder",
            Self::MotionAbility => "motion_ability",
        }
    }

    pub fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "basic_information" | "basicInformation" => Self::BasicInformation,
            "machine_gcode" | "machineGcode" => Self::MachineGcode,
            "multimaterial" => Self::Multimaterial,
            "extruder" => Self::Extruder,
            "motion_ability" | "motionAbility" => Self::MotionAbility,
            _ => return None,
        })
    }
}

/// External inputs shared by the printer page rules. All other printer values come from the
/// edited printer config in the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrinterRuleInput {
    pub page: PrinterRulePage,
    pub auto_calculate_flush: bool,
}

impl Default for PrinterRulePage {
    fn default() -> Self {
        Self::BasicInformation
    }
}

/// `TabPrinter::toggle_options` (`Tab.cpp:6758-7127`), including the firmware-retraction
/// `load_config` second round.
pub fn printer_toggle_options(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    input: PrinterRuleInput,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let initial = config.clone();
    let mut toggle = toggle::Toggle::new(config, facts, input, answers, checkboxes);
    toggle.run();
    let calls = toggle.calls;
    let messages = toggle.messages;
    let changes = value::final_changes(&initial, config);
    ConfigChangeOutcome {
        messages,
        fields: crate::config_rules::ConfigRuleOutcome {
            calls,
            changes: changes.clone(),
        },
        changes,
        app_config_writes: Vec::new(),
        result: crate::config_rules::ValueChangeResult::None,
    }
}
