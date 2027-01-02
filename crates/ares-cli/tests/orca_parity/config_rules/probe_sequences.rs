use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::Command;

use ares_core::config_rules::{
    PrinterRuleInput, PrinterRulePage, RuleRun, ValueChangeState, change_print_fff_config,
    check_layer_height, filament_change, filament_toggle_options, filament_update, printer_change,
    printer_extruder_count, printer_toggle_options, printer_update,
    show_spiral_mode_settings_dialog, tab_value_change, update_print_fff_config,
};
use ares_core::{DynamicPrintConfig, print_fff_rules};
use serde_json::{Value, json};

use super::cases::{Case, CaseCall, Sequence};
use super::compare::{Outcome, compare};
use super::probe_case::{case_json, dialog_answer};

pub(super) fn step_outcome(
    config: &mut DynamicPrintConfig,
    state: &mut ValueChangeState,
    step: &Case,
) -> Result<Outcome, String> {
    match &step.call {
        CaseCall::Toggle => Ok(Outcome::Toggle(print_fff_rules(config, &step.facts))),
        CaseCall::Update {
            answers,
            checkboxes,
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Value(update_print_fff_config(
                config,
                RuleRun {
                    facts: &step.facts,
                    state,
                    answers: &answers,
                    checkboxes,
                },
            )))
        }
        CaseCall::CheckLayerHeight {
            answers,
            checkboxes,
        } => Ok(Outcome::Value(check_layer_height(
            config,
            &step.facts,
            &answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>(),
            checkboxes,
        ))),
        CaseCall::ShowSpiral {
            is_object_config,
            answers,
            checkboxes,
        } => Ok(Outcome::Value(show_spiral_mode_settings_dialog(
            config,
            &step.facts,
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
                config,
                RuleRun {
                    facts: &step.facts,
                    state,
                    answers: &answers,
                    checkboxes,
                },
                opt_key,
            )))
        }
        CaseCall::FilamentToggle => Ok(Outcome::Toggle(filament_toggle_options(
            config,
            &step.facts,
        ))),
        CaseCall::FilamentUpdate {
            answers,
            checkboxes,
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(filament_update(
                config,
                &step.facts,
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
                config,
                &step.facts,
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
                config,
                &step.facts,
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
                config,
                RuleRun {
                    facts: &step.facts,
                    state,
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
                config,
                RuleRun {
                    facts: &step.facts,
                    state,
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
                config,
                RuleRun {
                    facts: &step.facts,
                    state,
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
        CaseCall::Change {
            opt_key,
            answers,
            checkboxes,
            ..
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::Change(change_print_fff_config(
                config,
                RuleRun {
                    facts: &step.facts,
                    state,
                    answers: &answers,
                    checkboxes,
                },
                opt_key,
            )))
        }
    }
}

pub(super) fn check_sequences(probe: &Path, sequences: &[Sequence]) -> Result<(), String> {
    let mut errors = Vec::new();
    for (seq_index, sequence) in sequences.iter().enumerate() {
        let input = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
        {
            let mut writer = std::io::BufWriter::new(input.as_file());
            for step in &sequence.steps {
                let mut value = case_json(step);
                value["sequence_id"] = json!(seq_index as i32);
                serde_json::to_writer(&mut writer, &value).map_err(|error| error.to_string())?;
                writer.write_all(b"\n").map_err(|error| error.to_string())?;
            }
            writer.flush().map_err(|error| error.to_string())?;
        }
        let output = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
        let status = Command::new(probe)
            .stdin(File::open(input.path()).map_err(|error| error.to_string())?)
            .stdout(
                output
                    .as_file()
                    .try_clone()
                    .map_err(|error| error.to_string())?,
            )
            .stderr(std::process::Stdio::inherit())
            .status()
            .map_err(|error| format!("spawn probe: {error}"))?;
        if !status.success() {
            return Err(format!("probe exited with {status}"));
        }
        let reader = BufReader::new(File::open(output.path()).map_err(|error| error.to_string())?);
        let mut outputs = reader.lines();
        let mut config = DynamicPrintConfig::full_print_config();
        let mut state = ValueChangeState::default();
        let mut facts = sequence.steps[0].facts.clone();
        for (step_index, step) in sequence.steps.iter().enumerate() {
            let mut step = step.clone();
            step.facts = facts.clone();
            let line = outputs
                .next()
                .ok_or_else(|| {
                    format!(
                        "probe output ended before {} step {step_index}",
                        sequence.label
                    )
                })?
                .map_err(|error| error.to_string())?;
            let probe_value: Value =
                serde_json::from_str(&line).map_err(|error| error.to_string())?;
            for (key, value) in &step.config {
                config
                    .set_deserialize_strict(key, value)
                    .map_err(|error| format!("Rust rejected {key}={value}: {error}"))?;
            }
            if let CaseCall::Tab { opt_key, value, .. }
            | CaseCall::Change { opt_key, value, .. }
            | CaseCall::PrinterChange { opt_key, value, .. } = &step.call
            {
                config
                    .set_deserialize_strict(opt_key, value)
                    .map_err(|error| format!("Rust rejected {opt_key}={value}: {error}"))?;
            }
            let outcome = match step_outcome(&mut config, &mut state, &step) {
                Ok(outcome) => outcome,
                Err(error) => {
                    errors.push(format!("{} step {step_index}: {error}", sequence.label));
                    continue;
                }
            };
            let writes = match &outcome {
                Outcome::Value(value) => value.app_config_writes.clone(),
                Outcome::Change(change) => change.app_config_writes.clone(),
                Outcome::Toggle(_) => Vec::new(),
            };
            if writes.iter().any(|write| {
                write.key == "no_warn_mixed_sublayer_variable_layer" && write.value == "1"
            }) {
                facts.no_warn_mixed_sublayer_variable_layer = true;
            }
            if let Err(error) = compare(&probe_value, &outcome) {
                errors.push(format!("{} step {step_index}: {error}", sequence.label));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
