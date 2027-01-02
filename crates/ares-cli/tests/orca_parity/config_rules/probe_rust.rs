use ares_core::config_rules::{
    PrinterRuleInput, PrinterRulePage, RuleRun, ValueChangeState, change_print_fff_config,
    check_layer_height, filament_change, filament_toggle_options, filament_update, printer_change,
    printer_extruder_count, printer_toggle_options, printer_update,
    show_spiral_mode_settings_dialog, tab_value_change, update_print_fff_config,
};
use ares_core::{DynamicPrintConfig, print_fff_rules};

use super::cases::{Case, CaseCall};
use super::compare::Outcome;
use super::probe_case::dialog_answer;

fn build_config(case: &Case) -> Result<DynamicPrintConfig, String> {
    let mut config = DynamicPrintConfig::full_print_config();
    for (key, value) in &case.config {
        config
            .set_deserialize_strict(key, value)
            .map_err(|error| format!("Rust rejected {key}={value}: {error}"))?;
    }
    if let CaseCall::Tab { opt_key, value, .. }
    | CaseCall::Change { opt_key, value, .. }
    | CaseCall::FilamentChange { opt_key, value, .. } = &case.call
    {
        let key = opt_key.split('#').next().unwrap_or(opt_key);
        config
            .set_deserialize_strict(key, value)
            .map_err(|error| format!("Rust rejected {key}={value}: {error}"))?;
    }
    apply_printer_change(&mut config, case)?;
    Ok(config)
}

fn change_index(pure: &str, suffix: usize, case: &Case, active_extruder: i32) -> usize {
    if suffix != 0 {
        return suffix;
    }
    match pure {
        "retract_before_wipe" | "retract_after_wipe" | "long_retractions_when_cut" => {
            case.facts.variant_index.max(0) as usize
        }
        "min_layer_height" | "max_layer_height" => active_extruder.max(0) as usize,
        _ => suffix,
    }
}

fn apply_printer_change(config: &mut DynamicPrintConfig, case: &Case) -> Result<(), String> {
    let CaseCall::PrinterChange {
        opt_key,
        value,
        active_extruder,
        ..
    } = &case.call
    else {
        return Ok(());
    };
    let (pure, suffix) = match opt_key.split_once('#') {
        Some((pure, suffix)) => (pure, suffix.parse::<usize>().ok()),
        None => (*opt_key, None),
    };
    let Some(suffix) = suffix.filter(|_| pure != *opt_key) else {
        return config
            .set_deserialize_strict(pure, value)
            .map_err(|error| format!("Rust rejected {pure}={value}: {error}"));
    };
    let index = change_index(pure, suffix, case, *active_extruder);
    let wire = config.token(pure).unwrap_or("").to_owned();
    let mut parts: Vec<String> = if wire.is_empty() {
        vec![String::new()]
    } else {
        wire.split(',').map(str::to_owned).collect()
    };
    if parts.len() <= index {
        let first = parts.first().cloned().unwrap_or_default();
        parts.resize(index + 1, first);
    }
    parts[index] = (*value).to_owned();
    let token = parts.join(",");
    config
        .set_deserialize_strict(pure, &token)
        .map_err(|error| format!("Rust rejected {pure}={token}: {error}"))
}

pub(super) fn rust_outcome(case: &Case) -> Result<Outcome, String> {
    let mut config = build_config(case)?;
    let mut state = ValueChangeState::default();
    match &case.call {
        CaseCall::Toggle => Ok(Outcome::Toggle(print_fff_rules(&mut config, &case.facts))),
        CaseCall::Update {
            answers,
            checkboxes,
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Value(update_print_fff_config(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes,
                },
            )))
        }
        CaseCall::CheckLayerHeight {
            answers,
            checkboxes,
        } => Ok(Outcome::Value(check_layer_height(
            &mut config,
            &case.facts,
            &answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>(),
            checkboxes,
        ))),
        CaseCall::ShowSpiral {
            is_object_config,
            answers,
            checkboxes,
        } => Ok(Outcome::Value(show_spiral_mode_settings_dialog(
            &mut config,
            &case.facts,
            *is_object_config,
            &answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>(),
            checkboxes,
        ))),
        CaseCall::Tab {
            opt_key,
            answers,
            checkboxes,
            ..
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Value(tab_value_change(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes,
                },
                opt_key,
            )))
        }
        CaseCall::Change {
            opt_key,
            answers,
            checkboxes,
            ..
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(change_print_fff_config(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes,
                },
                opt_key,
            )))
        }
        CaseCall::FilamentToggle => Ok(Outcome::Toggle(filament_toggle_options(
            &mut config,
            &case.facts,
        ))),
        CaseCall::FilamentUpdate {
            answers,
            checkboxes,
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(filament_update(
                &mut config,
                &case.facts,
                &answers,
                checkboxes,
            )))
        }
        CaseCall::FilamentChange {
            opt_key,
            answers,
            checkboxes,
            ..
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(filament_change(
                &mut config,
                &case.facts,
                opt_key,
                &answers,
                checkboxes,
            )))
        }
        CaseCall::PrinterToggle {
            page,
            answers,
            checkboxes,
        } => {
            let page = if page.is_empty() {
                PrinterRulePage::Other
            } else {
                PrinterRulePage::parse(page)
                    .ok_or_else(|| format!("unknown printer page {page}"))?
            };
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(printer_toggle_options(
                &mut config,
                &case.facts,
                PrinterRuleInput {
                    page,
                    auto_calculate_flush: false,
                    active_extruder: 0,
                },
                &answers,
                checkboxes,
            )))
        }
        CaseCall::PrinterChange {
            page,
            opt_key,
            auto_calculate_flush,
            active_extruder,
            answers,
            checkboxes,
            ..
        } => {
            let page = PrinterRulePage::parse(page)
                .ok_or_else(|| format!("unknown printer page {page}"))?;
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(printer_change(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes,
                },
                PrinterRuleInput {
                    page,
                    auto_calculate_flush: *auto_calculate_flush,
                    active_extruder: *active_extruder,
                },
                opt_key,
            )))
        }
        CaseCall::PrinterExtruderCount(count) => {
            let page = PrinterRulePage::parse(count.page)
                .ok_or_else(|| format!("unknown printer page {}", count.page))?;
            let answers = count
                .answers
                .iter()
                .map(|a| dialog_answer(a))
                .collect::<Vec<_>>();
            Ok(Outcome::Change(printer_extruder_count(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes: &count.checkboxes,
                },
                PrinterRuleInput {
                    page,
                    auto_calculate_flush: count.auto_calculate_flush,
                    active_extruder: count.active_extruder,
                },
                count.count,
            )))
        }
        CaseCall::PrinterUpdate(update) => {
            let page = PrinterRulePage::parse(update.page)
                .ok_or_else(|| format!("unknown printer page {}", update.page))?;
            let answers = update
                .answers
                .iter()
                .map(|a| dialog_answer(a))
                .collect::<Vec<_>>();
            state.was_belt_printer = update.was_belt_printer;
            state.belt_synced_tilt_x = update.belt_synced_tilt_x;
            state.belt_synced_tilt_y = update.belt_synced_tilt_y;
            Ok(Outcome::Change(printer_update(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes: &update.checkboxes,
                },
                PrinterRuleInput {
                    page,
                    auto_calculate_flush: update.auto_calculate_flush,
                    active_extruder: update.active_extruder,
                },
                update.preset_loaded,
            )))
        }
    }
}
