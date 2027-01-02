use crate::DynamicPrintConfig;
use crate::config_rules::{ConfigRuleCall, ConfigRuleCallKind, ConfigRuleFacts, FilamentRulePage};

use super::value;

const RETRACTION_KEYS: &[&str] = &[
    "filament_retraction_length",
    "filament_z_hop",
    "filament_z_hop_types",
    "filament_retract_lift_above",
    "filament_retract_lift_below",
    "filament_retract_lift_enforce",
    "filament_retraction_speed",
    "filament_deretraction_speed",
    "filament_retract_restart_extra",
    "filament_retract_length_toolchange",
    "filament_retract_restart_extra_toolchange",
    "filament_retraction_minimum_travel",
    "filament_retract_when_changing_layer",
    "filament_wipe",
    "filament_wipe_distance",
    "filament_retract_before_wipe",
    "filament_retract_after_wipe",
    "filament_long_retractions_when_cut",
    "filament_retraction_distances_when_cut",
];

const IRONING_KEYS: &[&str] = &[
    "filament_ironing_flow",
    "filament_ironing_spacing",
    "filament_ironing_inset",
    "filament_ironing_speed",
];

const RETRACTION_REASON: &str = "Set the filament retraction length above zero, or use the printer's value, to edit this setting.";
const LONG_RETRACTION_LINE_REASON: &str =
    "The printer profile must allow filament overrides for long retraction when cutting.";
const CUT_DISTANCE_LINE_REASON: &str = "Allow long retraction when cutting in the printer profile and enable it in the filament profile to use this setting.";

fn push_call(calls: &mut Vec<ConfigRuleCall>, call: ConfigRuleCall) {
    calls.push(call);
}

fn field_call(
    calls: &mut Vec<ConfigRuleCall>,
    key: &'static str,
    enabled: bool,
    index: i32,
    reason: &'static str,
) {
    push_call(
        calls,
        ConfigRuleCall {
            key,
            kind: ConfigRuleCallKind::Field,
            enabled: Some(enabled),
            index,
            reason,
            label: "",
            checked: false,
            values: Vec::new(),
            page: "",
        },
    );
}

fn line_call(
    calls: &mut Vec<ConfigRuleCall>,
    key: &'static str,
    enabled: bool,
    index: i32,
    reason: &'static str,
) {
    push_call(
        calls,
        ConfigRuleCall {
            key,
            kind: ConfigRuleCallKind::Line,
            enabled: Some(enabled),
            index,
            reason,
            label: "",
            checked: false,
            values: Vec::new(),
            page: "",
        },
    );
}

fn override_call(calls: &mut Vec<ConfigRuleCall>, key: &'static str, enabled: bool, checked: bool) {
    push_call(
        calls,
        ConfigRuleCall {
            key,
            kind: ConfigRuleCallKind::Override,
            enabled: Some(enabled),
            index: -1,
            reason: "",
            label: "",
            checked,
            values: Vec::new(),
            page: "",
        },
    );
}

fn extruder_index(config: &DynamicPrintConfig, variant: usize) -> usize {
    let size = match config.option("filament_retraction_length") {
        crate::project_slice::gcode_emit::wipe_tower::estimate::config::ConfigValue::Floats(
            values,
        ) => values.len(),
        _ => 0,
    };
    if variant < size { variant } else { 0 }
}

pub(super) fn run(
    config: &DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    calls: &mut Vec<ConfigRuleCall>,
) {
    if facts.filament_page != FilamentRulePage::SettingOverrides {
        return;
    }
    let variant = value::variant_index(facts);
    let idx = extruder_index(config, variant);
    let have_retract_length = value::is_nil_at(config, "filament_retraction_length", idx)
        || value::float_at(config, "filament_retraction_length", idx) > 0.0;
    let machine_enabled = facts.printer.enable_long_retraction_when_cut == 2;
    let filament_enabled = value::bool_at(config, "filament_long_retractions_when_cut", idx);

    for &key in RETRACTION_KEYS {
        let dependency_enabled = have_retract_length
            || matches!(
                key,
                "filament_retraction_length"
                    | "filament_retract_length_toolchange"
                    | "filament_retract_restart_extra_toolchange"
            );
        let is_checked = dependency_enabled && !value::is_nil_at(config, key, idx);
        override_call(calls, key, dependency_enabled, is_checked);
        let dependency_reason = if dependency_enabled {
            ""
        } else {
            RETRACTION_REASON
        };
        if key == "filament_long_retractions_when_cut" {
            line_call(
                calls,
                key,
                machine_enabled,
                (idx + 256) as i32,
                LONG_RETRACTION_LINE_REASON,
            );
            field_call(
                calls,
                key,
                is_checked && machine_enabled,
                -1,
                dependency_reason,
            );
        } else if key == "filament_retraction_distances_when_cut" {
            line_call(
                calls,
                key,
                filament_enabled && machine_enabled,
                (idx + 256) as i32,
                CUT_DISTANCE_LINE_REASON,
            );
            field_call(
                calls,
                key,
                is_checked && filament_enabled && machine_enabled,
                -1,
                dependency_reason,
            );
        } else {
            field_call(calls, key, is_checked, -1, dependency_reason);
        }
    }

    for &key in IRONING_KEYS {
        let is_checked = !value::is_nil_at(config, key, idx);
        override_call(calls, key, true, is_checked);
        field_call(calls, key, is_checked, -1, "");
    }
}
