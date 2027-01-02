#[path = "cases.rs"]
mod cases;
#[path = "compare.rs"]
mod compare;
#[path = "filament_cases.rs"]
mod filament_cases;
#[path = "filament_random.rs"]
mod filament_random;
#[path = "filament_variant_cases.rs"]
mod filament_variant_cases;
#[path = "printer_cases.rs"]
mod printer_cases;
#[path = "printer_extruder_count_cases.rs"]
mod printer_extruder_count_cases;
#[path = "printer_page_cases.rs"]
mod printer_page_cases;
#[path = "printer_random.rs"]
mod printer_random;
#[path = "printer_update_cases.rs"]
mod printer_update_cases;
#[path = "printer_value_cases.rs"]
mod printer_value_cases;
#[path = "printer_variant_cases.rs"]
mod printer_variant_cases;
#[path = "probe.rs"]
mod probe;
#[path = "probe_case.rs"]
mod probe_case;
#[path = "probe_filaments.rs"]
mod probe_filaments;
#[path = "probe_rust.rs"]
mod probe_rust;
#[path = "probe_sequences.rs"]
mod probe_sequences;
#[path = "tokens.rs"]
mod tokens;
#[path = "value_cases.rs"]
mod value_cases;

#[test]
fn print_toggle_rules_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };

    let (single_cases, skipped) = cases::single_option_cases();
    assert!(
        skipped.is_empty(),
        "options without an alternative value: {skipped:?}"
    );
    let default_cases = cases::default_cases();
    let v255_cases = cases::v255_cases();
    let random_count = std::env::var("ARES_CONFIG_RULES_RANDOM")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(500);
    let random_cases = cases::random_cases(random_count);

    let mut failures = Vec::new();
    for (name, cases) in [
        ("default", default_cases.as_slice()),
        ("v2.5.5", v255_cases.as_slice()),
        ("single", single_cases.as_slice()),
        ("random", random_cases.as_slice()),
    ] {
        if let Err(error) = probe::check_cases(&probe, cases) {
            failures.push(format!("{name}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn empty_nullable_vector_lists_reach_rules_without_panic() {
    use std::io::{Cursor, Read, Write};

    use ares_core::config_rules::{ConfigRuleFacts, ConfigRulePage, PrinterRuleFacts};
    use ares_core::{
        BeltRotationAxis, DynamicPrintConfig, GCodeFlavor, OptionMode, WipeTowerType,
        encode_config_value_by_key, load_project, print_fff_rules,
    };
    use serde_json::json;

    let base = include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            settings["default_acceleration"] = json!([]);
            settings["default_jerk"] = json!([]);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    let project_bytes = writer.finish().unwrap().into_inner();
    let project = load_project(&project_bytes).expect("project with empty nullable lists loads");
    assert!(matches!(
        project
            .settings()
            .process
            .object
            .default_acceleration
            .0
            .as_slice(),
        [ares_core::Nullable::Value(value)] if value.0 == 0.0
    ));
    assert!(matches!(
        project.settings().process.object.default_jerk.0.as_slice(),
        [ares_core::Nullable::Value(value)] if value.0 == 0.0
    ));

    let mut config = DynamicPrintConfig::full_print_config();
    for key in ["default_acceleration", "default_jerk"] {
        let token = encode_config_value_by_key(key, "[]").unwrap();
        config
            .set_deserialize_strict(key, &token)
            .unwrap_or_else(|error| panic!("{key} token {token:?}: {error}"));
    }
    let facts = ConfigRuleFacts {
        printer: PrinterRuleFacts {
            gcode_flavor: GCodeFlavor::MarlinFirmware,
            belt_printer: false,
            belt_slice_rotation: BeltRotationAxis::X,
            belt_slice_rotation_angle: 0.0,
            machine_max_junction_deviation: 0.0,
            single_extruder_multi_material: false,
            wipe_tower_type: WipeTowerType::Type2,
            enable_belt_purge_tower: false,
            purge_in_prime_tower: false,
            support_wrapping_detection: true,
            printer_structure: ares_core::PrinterStructure::Undefine,
            min_layer_height: vec![0.05],
            max_layer_height: vec![0.3],
            extruder_max_nozzle_count: vec![Some(1)],
            auxiliary_fan: false,
            support_air_filtration: true,
            support_multi_bed_types: false,
            pellet_modded_printer: false,
            support_chamber_temp_control: true,
            enable_long_retraction_when_cut: 0,
            nozzle_diameter: vec![0.4],
            retract_before_wipe: vec![100.0],
            retract_after_wipe: vec![0.0],
        },
        page: ConfigRulePage::Global,
        filament_page: ares_core::config_rules::FilamentRulePage::Filament,
        printer_page: Default::default(),
        project_bed_type: None,
        mode: OptionMode::Simple,
        variant_index: 0,
        is_bbl_printer: false,
        filaments: vec![ares_core::config_rules::FilamentRuleFacts::default()],
        mixed_filaments: Vec::new(),
        model_materials: Vec::new(),
        has_variable_layer: false,
        no_warn_mixed_sublayer_variable_layer: false,
        plate_filament_ids: std::collections::BTreeMap::new(),
    };
    let outcome = print_fff_rules(&mut config, &facts);
    assert!(outcome.calls.iter().any(|call| call.key == "default_jerk"));
}

#[test]
fn filament_rules_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };
    let targeted = filament_cases::targeted_cases();
    let random_count = std::env::var("ARES_CONFIG_RULES_FILAMENT_RANDOM")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(250);
    let random = filament_random::random_cases(random_count);
    let mut failures = Vec::new();
    for (name, cases) in [
        ("filament targeted", targeted.as_slice()),
        ("filament random", random.as_slice()),
    ] {
        if let Err(error) = probe::check_cases(&probe, cases) {
            failures.push(format!("{name}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn value_change_rules_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };
    let targeted = value_cases::targeted_cases();
    let random_count = std::env::var("ARES_CONFIG_RULES_VALUE_RANDOM")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(250);
    let random = value_cases::random_cases(random_count);
    let sequences = value_cases::sequence_cases(12);
    let mut failures = Vec::new();
    for (name, cases) in [
        ("targeted", targeted.as_slice()),
        ("random", random.as_slice()),
    ] {
        if let Err(error) = probe::check_cases(&probe, cases) {
            failures.push(format!("value {name}: {error}"));
        }
    }
    if let Err(error) = probe_sequences::check_sequences(&probe, &sequences) {
        failures.push(format!("value sequences: {error}"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn printer_toggle_rules_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };
    let targeted = printer_cases::toggle_cases();
    let random_count = std::env::var("ARES_CONFIG_RULES_PRINTER_RANDOM")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(120);
    let random = printer_random::toggle_random_cases(random_count);
    let mut failures = Vec::new();
    for (name, cases) in [
        ("printer toggle targeted", targeted.as_slice()),
        ("printer toggle random", random.as_slice()),
    ] {
        if let Err(error) = probe::check_cases(&probe, cases) {
            failures.push(format!("{name}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn printer_change_rules_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };
    let mut targeted = printer_cases::change_cases();
    targeted.extend(printer_variant_cases::cases());
    targeted.extend(printer_update_cases::cases());
    targeted.extend(printer_extruder_count_cases::cases());
    let random_count = std::env::var("ARES_CONFIG_RULES_PRINTER_CHANGE_RANDOM")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(80);
    let random = printer_random::change_random_cases(random_count);
    let mut failures = Vec::new();
    for (name, cases) in [
        ("printer change targeted", targeted.as_slice()),
        ("printer change random", random.as_slice()),
    ] {
        if let Err(error) = probe::check_cases(&probe, cases) {
            failures.push(format!("{name}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn printer_extruder_dead_retract_length_and_last_wipe_distance_call() {
    use ares_core::config_rules::{PrinterRuleInput, PrinterRulePage, printer_toggle_options};
    use ares_core::{DynamicPrintConfig, encode_config_value_by_key};

    let mut config = DynamicPrintConfig::full_print_config();
    config
        .set_deserialize_strict("use_firmware_retraction", "1")
        .unwrap();
    config
        .set_deserialize_strict("retraction_length", "0.8")
        .unwrap();
    config
        .set_deserialize_strict("retract_before_wipe", "50")
        .unwrap();
    config
        .set_deserialize_strict(
            "wipe",
            &encode_config_value_by_key("wipe", "[true]").unwrap(),
        )
        .unwrap();
    let facts = cases::context(0);
    let outcome = printer_toggle_options(
        &mut config,
        &facts,
        PrinterRuleInput {
            page: PrinterRulePage::Extruder,
            auto_calculate_flush: true,
            active_extruder: 0,
        },
        &[ares_core::config_rules::DialogAnswer::Yes],
        &[],
    );
    let calls = &outcome.fields.calls;
    assert!(!calls.iter().any(|call| call.key == "retract_length"));
    assert!(!calls.iter().any(|call| call.key == "retraction_length"));
    let wipe_distance: Vec<_> = calls
        .iter()
        .filter(|call| call.key == "wipe_distance")
        .collect();
    assert_eq!(wipe_distance.len(), 2);
    assert!(calls.iter().all(|call| call.page == "extruder"));
    assert!(
        outcome
            .messages
            .iter()
            .any(|message| message.title == "Firmware Retraction")
    );
}

#[test]
fn printer_rules_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };
    let cases = printer_page_cases::cases();
    probe::check_cases(&probe, &cases).unwrap();
    printer_page_cases::check_shaper_values(&cases);
}

#[test]
fn printer_value_changes_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CONFIG_RULES_BIN") else {
        return;
    };
    let cases = printer_value_cases::cases();
    probe::check_cases(&probe, &cases).unwrap();
}
