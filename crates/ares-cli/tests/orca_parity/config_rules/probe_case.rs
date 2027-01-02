use ares_core::config_rules::DialogAnswer;
use serde_json::{Value, json};

use super::cases::{Case, CaseCall};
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
        CaseCall::PrinterToggle {
            page,
            answers,
            checkboxes,
        } => {
            if !page.is_empty() {
                out["printer_page"] = json!(page);
            }
            ("printer_toggle", answers.clone(), checkboxes.clone())
        }
        CaseCall::PrinterExtruderCount(count) => {
            out["printer_page"] = json!(count.page);
            out["auto_calculate_flush"] = json!(count.auto_calculate_flush);
            out["active_extruder"] = json!(count.active_extruder);
            out["extruder_count"] = json!(count.count);
            (
                "printer_extruder_count",
                count.answers.clone(),
                count.checkboxes.clone(),
            )
        }
        CaseCall::PrinterUpdate(update) => {
            out["printer_page"] = json!(update.page);
            out["auto_calculate_flush"] = json!(update.auto_calculate_flush);
            out["active_extruder"] = json!(update.active_extruder);
            out["preset_loaded"] = json!(update.preset_loaded);
            out["printer_state"] = json!({
                "was_belt_printer": update.was_belt_printer,
                "belt_synced_tilt_x": update.belt_synced_tilt_x,
                "belt_synced_tilt_y": update.belt_synced_tilt_y,
            });
            (
                "printer_update",
                update.answers.clone(),
                update.checkboxes.clone(),
            )
        }
        CaseCall::PrinterChange {
            page,
            opt_key,
            value,
            auto_calculate_flush,
            active_extruder,
            answers,
            checkboxes,
        } => {
            out["printer_page"] = json!(page);
            out["auto_calculate_flush"] = json!(auto_calculate_flush);
            out["active_extruder"] = json!(active_extruder);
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

pub(super) use super::probe_rust::rust_outcome;
