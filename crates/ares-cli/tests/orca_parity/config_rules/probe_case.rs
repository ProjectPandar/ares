use ares_core::config_rules::{
    DialogAnswer, RuleRun, ValueChangeState, change_print_fff_config, check_layer_height,
    filament_change, filament_toggle_options, filament_update, printer_change,
    printer_toggle_options, printer_update, show_spiral_mode_settings_dialog, tab_value_change,
    update_print_fff_config,
};
use ares_core::{DynamicPrintConfig, print_fff_rules};
use serde_json::{Value, json};

use super::cases::{Case, CaseCall};
use super::compare::Outcome;
use super::tokens::mode_token;

fn filament_page_token(page: ares_core::config_rules::FilamentRulePage) -> &'static str {
    use ares_core::config_rules::FilamentRulePage as P;
    match page {
        P::Cooling => "cooling",
        P::Filament => "filament",
        P::SettingOverrides => "setting_overrides",
        P::Multimaterial => "multimaterial",
    }
}

fn printer_page_token(page: ares_core::config_rules::PrinterRulePage) -> &'static str {
    use ares_core::config_rules::PrinterRulePage as P;
    match page {
        P::BasicInformation => "basic",
        P::MachineGcode => "machineGcode",
        P::Multimaterial => "multimaterial",
        P::Extruder => "extruder",
        P::MotionAbility => "motionAbility",
        P::Other => "other",
    }
}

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
    let mut printer_json = json!({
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
        "auxiliary_fan": printer.auxiliary_fan,
        "support_air_filtration": printer.support_air_filtration,
        "support_multi_bed_types": printer.support_multi_bed_types,
        "pellet_modded_printer": printer.pellet_modded_printer,
        "support_chamber_temp_control": printer.support_chamber_temp_control,
        "enable_long_retraction_when_cut": printer.enable_long_retraction_when_cut,
        "nozzle_diameter": printer.nozzle_diameter,
        "retract_before_wipe": printer.retract_before_wipe,
        "retract_after_wipe": printer.retract_after_wipe,
    });
    if let Some(value) = case.config.get("support_parallel_printheads") {
        printer_json["support_parallel_printheads"] = json!(value);
    }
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
    let (filament_presets, filament_configs) =
        super::probe_filaments::fields(&case.facts.filaments);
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
        "filament_page": filament_page_token(case.facts.filament_page),
        "printer_page": printer_page_token(case.facts.printer_page),
        "bed_type": case.facts.project_bed_type.map(|bed| serde_json::to_value(bed).unwrap()),
        "mode": mode_token(case.facts.mode),
        "variant_index": case.facts.variant_index,
        "is_bbl": case.facts.is_bbl_printer,
        "filament_count": case.facts.filaments.len(),
        "filament_types": filament_types,
        "filament_soluble": filament_soluble,
        "filament_is_support": filament_is_support,
        "filament_presets": filament_presets,
        "filament_configs": filament_configs,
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
        CaseCall::FilamentToggle => ("filament_toggle", Vec::new(), Vec::new()),
        CaseCall::FilamentUpdate {
            answers,
            checkboxes,
        } => ("filament_update", answers.clone(), checkboxes.clone()),
        CaseCall::FilamentChange {
            opt_key,
            value,
            answers,
            checkboxes,
        } => {
            out["opt_key"] = json!(opt_key);
            out["value"] = json!(value);
            ("filament_change", answers.clone(), checkboxes.clone())
        }
        CaseCall::PrinterToggle => ("printer_toggle", Vec::new(), Vec::new()),
        CaseCall::PrinterUpdate {
            answers,
            checkboxes,
        } => ("printer_update", answers.clone(), checkboxes.clone()),
        CaseCall::PrinterChange {
            opt_key,
            value,
            answers,
            checkboxes,
        } => {
            out["opt_key"] = json!(opt_key);
            out["value"] = json!(value);
            ("printer_change", answers.clone(), checkboxes.clone())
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
    if let CaseCall::Tab { opt_key, value, .. }
    | CaseCall::Change { opt_key, value, .. }
    | CaseCall::FilamentChange { opt_key, value, .. }
    | CaseCall::PrinterChange { opt_key, value, .. } = &case.call
    {
        let key = opt_key.split('#').next().unwrap_or(opt_key);
        config
            .set_deserialize_strict(key, value)
            .map_err(|error| format!("Rust rejected {key}={value}: {error}"))?;
    }
    Ok(config)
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
        CaseCall::PrinterToggle => Ok(Outcome::PrinterToggle(printer_toggle_options(
            &mut config,
            &case.facts,
        ))),
        CaseCall::PrinterUpdate {
            answers,
            checkboxes,
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::PrinterValue(printer_update(
                &mut config,
                RuleRun {
                    facts: &case.facts,
                    state: &mut state,
                    answers: &answers,
                    checkboxes,
                },
            )))
        }
        CaseCall::PrinterChange {
            opt_key,
            answers,
            checkboxes,
            ..
        } => {
            let answers = answers.iter().map(|a| dialog_answer(a)).collect::<Vec<_>>();
            Ok(Outcome::PrinterValue(printer_change(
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
