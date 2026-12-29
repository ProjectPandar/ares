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
    pub active_extruder: i32,
}

impl Default for PrinterRulePage {
    fn default() -> Self {
        Self::BasicInformation
    }
}

const EXTRUDER_PAGE_OPTIONS: &[&str] = &[
    "nozzle_diameter",
    "nozzle_type",
    "nozzle_volume",
    "extruder_printable_height",
    "extruder_printable_area",
    "extruder_bed_exclude_volumes",
    "min_layer_height",
    "max_layer_height",
    "extruder_offset",
    "retraction_length",
    "z_hop",
    "travel_slope",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "z_hop_types",
    "retraction_speed",
    "deretraction_speed",
    "retraction_minimum_travel",
    "retract_when_changing_layer",
    "wipe",
    "wipe_distance",
    "retract_before_wipe",
    "retract_after_wipe",
    "retract_length_toolchange",
    "retract_restart_extra",
    "retract_restart_extra_toolchange",
    "long_retractions_when_cut",
    "retraction_distances_when_cut",
    "hotend_cooling_rate",
    "hotend_heating_rate",
    "nozzle_flush_dataset",
];
const PER_VARIANT_OPTIONS: &[&str] = &[
    "nozzle_volume",
    "retraction_length",
    "z_hop",
    "travel_slope",
    "retract_lift_above",
    "retract_lift_below",
    "retract_lift_enforce",
    "z_hop_types",
    "retraction_speed",
    "deretraction_speed",
    "retraction_minimum_travel",
    "retract_when_changing_layer",
    "wipe",
    "wipe_distance",
    "retract_before_wipe",
    "retract_after_wipe",
    "retract_length_toolchange",
    "retract_restart_extra",
    "retract_restart_extra_toolchange",
    "long_retractions_when_cut",
    "retraction_distances_when_cut",
    "nozzle_type",
    "printer_extruder_id",
    "printer_extruder_variant",
    "hotend_cooling_rate",
    "hotend_heating_rate",
    "nozzle_flush_dataset",
];

/// `TabPrinter::extruder_page_data_index` for the single Extruder page: field ids are
/// built with index 0 and re-targeted to the active extruder's variant index (per-variant
/// options) or the active extruder (per-extruder options).
pub(super) fn extruder_page_data_index(
    opt_key: &str,
    facts: &ConfigRuleFacts,
    input: PrinterRuleInput,
) -> Option<usize> {
    let pos = opt_key.find('#')?;
    if pos == 0 || &opt_key[pos + 1..] != "0" {
        return None;
    }
    let pure = &opt_key[..pos];
    if !EXTRUDER_PAGE_OPTIONS.contains(&pure) {
        return None;
    }
    if PER_VARIANT_OPTIONS.contains(&pure) {
        Some(facts.variant_index.max(0) as usize)
    } else {
        Some(input.active_extruder.max(0) as usize)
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
