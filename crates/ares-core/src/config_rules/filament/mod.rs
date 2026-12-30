//! `TabFilament::toggle_options`, `TabFilament::update`, `TabFilament::on_value_change` and
//! `ConfigManipulation::check_filament_*` (`Tab.cpp:4649-5447`, `ConfigManipulation.cpp:90-284`).

mod checks;
mod material;
mod overrides;
mod session;
mod toggle;
mod value;

use crate::DynamicPrintConfig;
use crate::config_rules::value_change::DialogAnswer;
use crate::config_rules::{
    ConfigChangeOutcome, ConfigRuleCall, ConfigRuleFacts, ConfigRuleOutcome, ValueChangeResult,
};

use session::{FilamentCursor, FilamentSession};

fn clamp_percent(value: f64) -> f64 {
    value.clamp(0.0, 100.0)
}

fn filament_value_at(facts: &ConfigRuleFacts, key: &str, index: usize) -> f64 {
    let values = if key == "retract_before_wipe" {
        &facts.printer.retract_before_wipe
    } else {
        &facts.printer.retract_after_wipe
    };
    clamp_percent(
        values
            .get(index)
            .or_else(|| values.first())
            .copied()
            .unwrap_or(0.0),
    )
}

fn retract_wipe_value(
    config: &DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    target: &str,
    index: usize,
) -> f64 {
    if !value::is_nil_at(config, target, index) {
        return clamp_percent(value::float_at(config, target, index));
    }
    let printer_key = target.strip_prefix("filament_").unwrap_or(target);
    filament_value_at(facts, printer_key, index)
}

fn retract_wipe_change(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    opt_key: &str,
    calls: &mut Vec<ConfigRuleCall>,
) {
    let Some(pos) = opt_key.find('#').filter(|&pos| pos > 0) else {
        return;
    };
    let pure = &opt_key[..pos];
    if pure != "filament_retract_after_wipe" && pure != "filament_retract_before_wipe" {
        return;
    }
    let index = opt_key[pos + 1..].parse::<usize>().unwrap_or(0);
    let incoming = value::float_at(config, pure, index);
    let value_for = |target: &str| {
        if pure == target && !incoming.is_nan() {
            clamp_percent(incoming)
        } else {
            retract_wipe_value(config, facts, target, index)
        }
    };
    let before = value_for("filament_retract_before_wipe");
    let after = value_for("filament_retract_after_wipe");
    let mut reload = false;
    let clamped = clamp_percent(incoming);
    if clamped != incoming {
        let slot = (!clamped.is_nan()).then_some(clamped);
        let _ = value::set_float_at(config, pure, index, slot);
        reload = true;
    }
    if after > 100.0 - before {
        let _ = value::set_float_at(
            config,
            "filament_retract_after_wipe",
            index,
            Some(100.0 - before),
        );
        reload = true;
    }
    if reload && facts.filament_page == crate::config_rules::FilamentRulePage::SettingOverrides {
        overrides::run(config, facts, calls);
    }
}

fn pellet_diameter_change(config: &mut DynamicPrintConfig, opt_key: &str) {
    if opt_key == "pellet_flow_coefficient" {
        let coefficient = value::float_at(config, "pellet_flow_coefficient", 0);
        let diameter = (4.0 / (std::f64::consts::PI * coefficient)).sqrt();
        let token = value::encode_floats("filament_diameter", &[diameter]);
        value::set_token(config, "filament_diameter", &token);
    } else if opt_key == "filament_diameter" {
        let diameter = value::float_at(config, "filament_diameter", 0);
        let coefficient = 4.0 / (diameter.powi(2) * std::f64::consts::PI);
        let token = value::encode_floats("pellet_flow_coefficient", &[coefficient]);
        value::set_token(config, "pellet_flow_coefficient", &token);
    }
}

fn toggle_fields(config: &mut DynamicPrintConfig, facts: &ConfigRuleFacts) -> ConfigRuleOutcome {
    let initial = config.clone();
    let mut calls = Vec::new();
    toggle::run(config, facts, &mut calls);
    ConfigRuleOutcome {
        calls,
        changes: value::final_changes(&initial, config),
    }
}

pub fn filament_toggle_options(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
) -> ConfigRuleOutcome {
    toggle_fields(config, facts)
}

pub fn filament_update(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let initial = config.clone();
    let mut cursor = FilamentCursor::new(answers, checkboxes);
    let messages = {
        let mut session = FilamentSession::new(config, facts, &mut cursor);
        checks::run_update_checks(&mut session);
        session.messages
    };
    let fields = toggle_fields(config, facts);
    ConfigChangeOutcome {
        messages,
        changes: value::final_changes(&initial, config),
        app_config_writes: Vec::new(),
        result: ValueChangeResult::None,
        fields,
    }
}

pub fn filament_change(
    config: &mut DynamicPrintConfig,
    facts: &ConfigRuleFacts,
    opt_key: &str,
    answers: &[DialogAnswer],
    checkboxes: &[bool],
) -> ConfigChangeOutcome {
    let initial = config.clone();
    let mut cursor = FilamentCursor::new(answers, checkboxes);
    let mut messages = Vec::new();
    {
        let mut session = FilamentSession::new(config, facts, &mut cursor);
        checks::run_pre_checks(&mut session, opt_key);
        messages.append(&mut session.messages);
    }
    let mut calls = Vec::new();
    retract_wipe_change(config, facts, opt_key, &mut calls);
    pellet_diameter_change(config, opt_key);
    if opt_key == "filament_long_retractions_when_cut" {
        let mut session = FilamentSession::new(config, facts, &mut cursor);
        checks::check_filament_long_retractions_when_cut(&mut session);
        messages.append(&mut session.messages);
    }
    {
        let mut session = FilamentSession::new(config, facts, &mut cursor);
        checks::run_update_checks(&mut session);
        messages.append(&mut session.messages);
    }
    let toggle_initial = config.clone();
    toggle::run(config, facts, &mut calls);
    ConfigChangeOutcome {
        messages,
        changes: value::final_changes(&initial, config),
        app_config_writes: Vec::new(),
        result: ValueChangeResult::None,
        fields: ConfigRuleOutcome {
            calls,
            changes: value::final_changes(&toggle_initial, config),
        },
    }
}
