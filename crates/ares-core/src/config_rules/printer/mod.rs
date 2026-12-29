//! `TabPrinter::toggle_options`, `update`/`update_fff`, extruder-count flows and the printer
//! branches of `Tab::on_value_change` (`Tab.cpp:2113-2670`, `5910-5940`, `6478-7255`).

mod extruder_count;
mod toggle;
mod value;
mod value_change;

use crate::DynamicPrintConfig;
use crate::config_rules::{
    ConfigChangeOutcome, ConfigRuleCall, ConfigRuleFacts, ConfigRuleOutcome, DialogAnswer,
    DialogMessage, ValueChangeResult, ValueChangeState,
};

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

pub(crate) struct PrinterUpdateRun {
    pub calls: Vec<ConfigRuleCall>,
    pub answers_used: usize,
    pub checkboxes_used: usize,
}

pub(super) fn apply_belt_tilt(config: &mut DynamicPrintConfig, state: &mut ValueChangeState) {
    let belt = value::bool_at(config, "belt_printer", 0);
    if belt {
        let axis = value::enum_at(config, "belt_slice_rotation");
        let angle = value::float_at(config, "belt_slice_rotation_angle", 0);
        let magnitude = angle.abs();
        let (tilt_x, tilt_y) = match axis.as_str() {
            "x" => (magnitude, 0.0),
            "y" => (0.0, magnitude),
            _ => (0.0, 0.0),
        };
        if value::float_at(config, "build_plate_tilt_x", 0) != tilt_x {
            value::set_float(config, "build_plate_tilt_x", tilt_x);
        }
        if value::float_at(config, "build_plate_tilt_y", 0) != tilt_y {
            value::set_float(config, "build_plate_tilt_y", tilt_y);
        }
        state.belt_synced_tilt_x = tilt_x;
        state.belt_synced_tilt_y = tilt_y;
    } else if state.was_belt_printer {
        if value::float_at(config, "build_plate_tilt_x", 0) == state.belt_synced_tilt_x {
            value::set_float(config, "build_plate_tilt_x", 0.0);
        }
        if value::float_at(config, "build_plate_tilt_y", 0) == state.belt_synced_tilt_y {
            value::set_float(config, "build_plate_tilt_y", 0.0);
        }
    }
    state.was_belt_printer = belt;
}

pub(crate) fn update_fff_and_toggle(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    state: &mut ValueChangeState,
    messages: &mut Vec<DialogMessage>,
    input: PrinterRuleInput,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> PrinterUpdateRun {
    apply_belt_tilt(config, state);
    let mut toggle =
        toggle::Toggle::new(config, facts, state, messages, input, answers, checkboxes);
    toggle.run();
    let answers_used = toggle.used_answers();
    let checkboxes_used = toggle.used_checkboxes();
    PrinterUpdateRun {
        calls: std::mem::take(&mut toggle.calls),
        answers_used,
        checkboxes_used,
    }
}

/// `TabPrinter::extruders_count_changed` (`Tab.cpp:5910-5936`) and the
/// `Preset::set_num_extruders` vector resizing it triggers.
pub fn printer_extruder_count(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    state: &mut ValueChangeState,
    input: PrinterRuleInput,
    extruder_count: usize,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let initial = config.clone();
    if value::extruder_count(config) == extruder_count {
        return ConfigChangeOutcome::default();
    }
    extruder_count::set_num_extruders(config, extruder_count);
    let mut messages = Vec::new();
    let run = update_fff_and_toggle(
        config,
        facts,
        state,
        &mut messages,
        input,
        answers,
        checkboxes,
    );
    let changes = value::final_changes(&initial, config);
    ConfigChangeOutcome {
        messages,
        fields: ConfigRuleOutcome {
            calls: run.calls,
            changes: changes.clone(),
        },
        changes,
        app_config_writes: Vec::new(),
        result: ValueChangeResult::None,
    }
}

/// `TabPrinter::on_preset_loaded` belt-transition reset (`Tab.cpp:6489-6491`).
pub fn printer_preset_loaded(config: &DynamicPrintConfig, state: &mut ValueChangeState) {
    state.was_belt_printer = value::bool_at(config, "belt_printer", 0);
    state.belt_synced_tilt_x = value::float_at(config, "build_plate_tilt_x", 0);
    state.belt_synced_tilt_y = value::float_at(config, "build_plate_tilt_y", 0);
}

/// `TabPrinter::update` -> `update_fff` + `toggle_options` (`Tab.cpp:7186-7254`).
pub fn printer_update(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    state: &mut ValueChangeState,
    input: PrinterRuleInput,
    preset_loaded: bool,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let initial = config.clone();
    if preset_loaded {
        printer_preset_loaded(config, state);
    }
    let mut messages = Vec::new();
    let run = update_fff_and_toggle(
        config,
        facts,
        state,
        &mut messages,
        input,
        answers,
        checkboxes,
    );
    let changes = value::final_changes(&initial, config);
    ConfigChangeOutcome {
        messages,
        fields: ConfigRuleOutcome {
            calls: run.calls,
            changes: changes.clone(),
        },
        changes,
        app_config_writes: Vec::new(),
        result: ValueChangeResult::None,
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
    let mut state = ValueChangeState::default();
    let mut messages = Vec::new();
    let calls;
    {
        let mut toggle = toggle::Toggle::new(
            config,
            facts,
            &mut state,
            &mut messages,
            input,
            answers,
            checkboxes,
        );
        toggle.run();
        calls = std::mem::take(&mut toggle.calls);
    }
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
