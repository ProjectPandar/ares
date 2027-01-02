//! `TabPrinter::toggle_options` (`Tab.cpp:6758-7125`): visible/enabled rules of
//! the printer settings window, in source order, split by page.

mod basic;
mod extruder;
mod extruder_count;
mod gcode;
mod motion;
mod multimaterial;

use super::print_toggle::Toggle;
use super::{ConfigRuleFacts, ConfigRuleOutcome};
use crate::DynamicPrintConfig;
use crate::config_rules::PrinterRulePage;

impl PrinterRulePage {
    pub const fn token(self) -> &'static str {
        match self {
            Self::BasicInformation => "basic_information",
            Self::MachineGcode => "machine_gcode",
            Self::Multimaterial => "multimaterial",
            Self::Extruder => "extruder",
            Self::MotionAbility => "motion_ability",
            Self::Other => "other",
        }
    }

    pub fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "basic" | "basic_information" | "basicInformation" => Self::BasicInformation,
            "machineGcode" | "machine_gcode" => Self::MachineGcode,
            "multimaterial" => Self::Multimaterial,
            "extruder" => Self::Extruder,
            "motionAbility" | "motion_ability" => Self::MotionAbility,
            "other" | "" => Self::Other,
            _ => return None,
        })
    }

    pub(crate) const fn all() -> [Self; 5] {
        [
            Self::BasicInformation,
            Self::MachineGcode,
            Self::Multimaterial,
            Self::Extruder,
            Self::MotionAbility,
        ]
    }
}

/// External inputs shared by the printer page rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrinterRuleInput {
    pub page: PrinterRulePage,
    pub auto_calculate_flush: bool,
    pub active_extruder: i32,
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

pub(crate) fn extruder_page_data_index(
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

pub(crate) fn set_num_extruders(config: &mut DynamicPrintConfig, count: usize) -> bool {
    extruder_count::set_num_extruders(config, count)
}

pub(crate) fn field_calls(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    page: PrinterRulePage,
) -> ConfigRuleOutcome {
    let mut toggle = Toggle {
        config,
        facts,
        calls: Vec::new(),
        changes: Vec::new(),
        reload: None,
        page: "",
    };
    for current in if page == PrinterRulePage::Other {
        PrinterRulePage::all().to_vec()
    } else {
        vec![page]
    } {
        toggle.page = current.token();
        match current {
            PrinterRulePage::BasicInformation => basic::run(&mut toggle),
            PrinterRulePage::MachineGcode => gcode::run(&mut toggle),
            PrinterRulePage::Multimaterial => multimaterial::run(&mut toggle),
            PrinterRulePage::Extruder => extruder::run(&mut toggle),
            PrinterRulePage::MotionAbility => motion::run(&mut toggle),
            PrinterRulePage::Other => {}
        }
    }
    ConfigRuleOutcome {
        calls: toggle.calls,
        changes: toggle.changes,
    }
}

pub fn printer_preset_loaded(config: &DynamicPrintConfig, state: &mut super::ValueChangeState) {
    use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;
    state.was_belt_printer = matches!(config.option("belt_printer"), ConfigValue::Bool(true));
    state.belt_synced_tilt_x = match config.option("build_plate_tilt_x") {
        ConfigValue::Float(value) => value,
        ConfigValue::Int(value) => value as f64,
        _ => 0.0,
    };
    state.belt_synced_tilt_y = match config.option("build_plate_tilt_y") {
        ConfigValue::Float(value) => value,
        ConfigValue::Int(value) => value as f64,
        _ => 0.0,
    };
}

pub use super::value_change::printer::{
    printer_change, printer_extruder_count, printer_toggle_options, printer_update,
};
