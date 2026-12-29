use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::Command;

use ares_core::config_rules::{
    DialogAnswer, RuleRun, ValueChangeState, change_print_fff_config, check_layer_height,
    show_spiral_mode_settings_dialog, tab_value_change, update_print_fff_config,
};
use ares_core::{DynamicPrintConfig, print_fff_rules};
use serde_json::{Value, json};

use super::cases::{Case, CaseCall};
use super::compare::{Outcome, compare};
use super::tokens::mode_token;

const CHUNK: usize = 250;

fn page_token(page: ares_core::config_rules::ConfigRulePage) -> &'static str {
    use ares_core::config_rules::ConfigRulePage as P;
    match page {
        P::Global => "global",
        P::Plate => "plate",
        P::Object => "object",
        P::Part => "part",
        P::HeightRange => "height_range",
    }
}

pub(super) fn dialog_answer(token: &str) -> DialogAnswer {
    match token {
        "yes" => DialogAnswer::Yes,
        "no" => DialogAnswer::No,
        "cancel" => DialogAnswer::Cancel,
        _ => DialogAnswer::Ok,
    }
}

pub(super) fn case_json(case: &Case) -> Value {
    let printer = &case.facts.printer;
    let printer_json = json!({
        "gcode_flavor": serde_json::to_value(printer.gcode_flavor).unwrap(),
        "belt_printer": printer.belt_printer,
        "belt_slice_rotation": serde_json::to_value(printer.belt_slice_rotation).unwrap(),
        "belt_slice_rotation_angle": printer.belt_slice_rotation_angle,
        "machine_max_junction_deviation": [printer.machine_max_junction_deviation],
        "single_extruder_multi_material": printer.single_extruder_multi_material,
        "wipe_tower_type": serde_json::to_value(printer.wipe_tower_type).unwrap(),
        "enable_belt_purge_tower": printer.enable_belt_purge_tower,
        "purge_in_prime_tower": printer.purge_in_prime_tower,
        "printer_structure": serde_json::to_value(printer.printer_structure).unwrap(),
        "min_layer_height": printer.min_layer_height,
        "max_layer_height": printer.max_layer_height,
        "extruder_max_nozzle_count": printer.extruder_max_nozzle_count,
    });
    let config: serde_json::Map<String, Value> = case
        .config
        .iter()
        .map(|(key, value)| (key.to_string(), Value::String(value.clone())))
        .collect();
    let filament_types: Vec<String> = case
        .facts
        .filaments
        .iter()
        .map(|filament| filament.filament_type.clone())
        .collect();
    let filament_soluble: Vec<bool> = case
        .facts
        .filaments
        .iter()
        .map(|filament| filament.filament_soluble)
        .collect();
    let filament_is_support: Vec<bool> = case
        .facts
        .filaments
        .iter()
        .map(|filament| filament.filament_is_support)
        .collect();
    let plate_config: serde_json::Map<String, Value> = case
        .facts
        .plate_filament_ids
        .iter()
        .map(|(key, value)| (key.clone(), json!(value)))
        .collect();
    let app_config = if case.facts.no_warn_mixed_sublayer_variable_layer {
        json!({"no_warn_mixed_sublayer_variable_layer": "1"})
    } else {
        json!({})
    };
    let mut out = json!({
        "config": config,
        "printer": printer_json,
        "support_wrapping_detection": printer.support_wrapping_detection,
        "page_kind": page_token(case.facts.page),
        "mode": mode_token(case.facts.mode),
        "variant_index": case.facts.variant_index,
        "is_bbl": case.facts.is_bbl_printer,
        "filament_count": case.facts.filaments.len(),
        "filament_types": filament_types,
        "filament_soluble": filament_soluble,
        "filament_is_support": filament_is_support,
        "mixed_filaments": case.facts.mixed_filaments,
        "model_materials": case.facts.model_materials,
        "has_variable_layer": case.facts.has_variable_layer,
        "app_config": app_config,
        "plate_config": plate_config,
    });
    let (call, answers, checkboxes) = match &case.call {
        CaseCall::Toggle => ("toggle_print_fff_options", Vec::new(), Vec::new()),
        CaseCall::Update {
            answers,
            checkboxes,
        } => (
            "update_print_fff_config",
            answers.clone(),
            checkboxes.clone(),
        ),
        CaseCall::CheckLayerHeight {
            answers,
            checkboxes,
        } => ("check_layer_height", answers.clone(), checkboxes.clone()),
        CaseCall::ShowSpiral {
            is_object_config,
            answers,
            checkboxes,
        } => {
            out["is_object_config"] = json!(is_object_config);
            (
                "show_spiral_mode_settings_dialog",
                answers.clone(),
                checkboxes.clone(),
            )
        }
        CaseCall::Tab {
            opt_key,
            value,
            answers,
            checkboxes,
        } => {
            out["opt_key"] = json!(opt_key);
            out["value"] = json!(value);
            ("tab_on_value_change", answers.clone(), checkboxes.clone())
        }
        CaseCall::Change {
            opt_key,
            value,
            answers,
            checkboxes,
        } => {
            out["opt_key"] = json!(opt_key);
            out["value"] = json!(value);
            ("change", answers.clone(), checkboxes.clone())
        }
    };
    out["call"] = json!(call);
    if !answers.is_empty() {
        out["answers"] = json!(answers);
    }
    if !checkboxes.is_empty() {
        out["checkboxes"] = json!(checkboxes);
    }
    out
}

fn build_config(case: &Case) -> Result<DynamicPrintConfig, String> {
    let mut config = DynamicPrintConfig::full_print_config();
    for (key, value) in &case.config {
        config
            .set_deserialize_strict(key, value)
            .map_err(|error| format!("Rust rejected {key}={value}: {error}"))?;
    }
    if let CaseCall::Tab { opt_key, value, .. } | CaseCall::Change { opt_key, value, .. } =
        &case.call
    {
        config
            .set_deserialize_strict(opt_key, value)
            .map_err(|error| format!("Rust rejected {opt_key}={value}: {error}"))?;
    }
    Ok(config)
}

fn rust_outcome(case: &Case) -> Result<Outcome, String> {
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
    }
}

fn run_chunk(probe: &Path, cases: &[Case]) -> Result<(), String> {
    let input = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
    {
        let mut writer = std::io::BufWriter::new(input.as_file());
        for case in cases {
            serde_json::to_writer(&mut writer, &case_json(case))
                .map_err(|error| error.to_string())?;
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
    let mut errors = Vec::new();
    for case in cases {
        let line = outputs
            .next()
            .ok_or_else(|| format!("probe output ended before {}", case.label))?
            .map_err(|error| error.to_string())?;
        let probe: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        let outcome = match rust_outcome(case) {
            Ok(outcome) => outcome,
            Err(error) => {
                errors.push(format!(
                    "{}: {error}; case config {:?} facts {:?}",
                    case.label, case.config, case.facts
                ));
                continue;
            }
        };
        if let Err(error) = compare(&probe, &outcome) {
            errors.push(format!(
                "{}: {error}\n  config={:?}\n  facts={:?}",
                case.label, case.config, case.facts
            ));
        }
    }
    if outputs.next().is_some() {
        return Err("probe emitted more lines than cases".to_owned());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        let total = errors.len();
        errors.truncate(12);
        if total > 12 {
            errors.push(format!("... {} more mismatches in this chunk", total - 12));
        }
        Err(errors.join("\n"))
    }
}

pub fn check_cases(probe: &Path, cases: &[Case]) -> Result<(), String> {
    let mut errors = Vec::new();
    for (chunk_index, chunk) in cases.chunks(CHUNK).enumerate() {
        if let Err(error) = run_chunk(probe, chunk) {
            errors.push(format!("chunk {chunk_index}: {error}"));
            if errors.len() >= 4 {
                break;
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
