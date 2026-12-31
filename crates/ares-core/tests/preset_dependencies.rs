//! Dependency dialog candidates (`Tab.cpp:8663-8682`): every non-default preset of
//! the kind in collection order, with printers filtered to the active technology.

use std::collections::{BTreeMap, BTreeSet};

use ares_core::{ConfigOverrides, PresetCatalogHandle, PresetRef, PresetSaveOptions, ProfileKind};
use serde_json::{Value, json};

fn vendor(name: &str, lists: Value, files: Value) -> Value {
    let mut index = json!({"name": name});
    for key in [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ] {
        if let Some(entries) = lists.get(key) {
            index[key] = entries.clone();
        }
    }
    json!({"id": name, "index": index, "files": files})
}

fn entry(sub_path: &str) -> Value {
    json!({"sub_path": sub_path})
}

fn acme_vendor() -> Value {
    vendor(
        "Acme",
        json!({
            "machine_model_list": [{"name": "ACME", "sub_path": "model.json"}],
            "machine_list": [
                entry("machine_common.json"),
                entry("machine_fff_a.json"),
                entry("machine_fff_b.json"),
                entry("machine_sla.json")
            ],
            "process_list": [
                entry("process_common.json"),
                entry("process_first.json"),
                entry("process_second.json")
            ],
            "filament_list": [entry("filament_plain.json"), entry("filament_limited.json")]
        }),
        json!({
            "model.json": {"name": "ACME", "nozzle_diameter": "0.4;0.6"},
            "machine_common.json": {
                "type": "machine", "name": "fdm_acme_common", "instantiation": "false",
                "printer_technology": "FFF", "printer_model": "ACME"
            },
            "machine_fff_a.json": {
                "type": "machine", "name": "Acme FFF A", "inherits": "fdm_acme_common",
                "from": "system", "instantiation": "true", "printer_variant": "0.4",
                "nozzle_diameter": [0.4]
            },
            "machine_fff_b.json": {
                "type": "machine", "name": "Acme FFF B", "inherits": "fdm_acme_common",
                "from": "system", "instantiation": "true", "printer_variant": "0.6",
                "nozzle_diameter": [0.6]
            },
            "machine_sla.json": {
                "type": "machine", "name": "Acme SLA", "from": "system",
                "instantiation": "true", "printer_technology": "SLA",
                "printer_model": "ACME", "printer_variant": "0.4",
                "nozzle_diameter": [0.4]
            },
            "process_common.json": {
                "type": "process", "name": "fdm_process_common", "instantiation": "false"
            },
            "process_first.json": {
                "type": "process", "name": "Acme FFF Process",
                "inherits": "fdm_process_common", "from": "system",
                "instantiation": "true", "layer_height": "0.2"
            },
            "process_second.json": {
                "type": "process", "name": "Acme Second Process",
                "inherits": "fdm_process_common", "from": "system",
                "instantiation": "true", "layer_height": "0.3"
            },
            "filament_plain.json": {
                "type": "filament", "name": "Acme PLA", "from": "system",
                "instantiation": "true", "filament_diameter": ["1.75"],
                "filament_type": ["PLA"]
            },
            "filament_limited.json": {
                "type": "filament", "name": "Acme Limited", "from": "system",
                "instantiation": "true", "filament_diameter": ["1.75"],
                "filament_type": ["PLA"], "compatible_printers": ["Acme FFF B"]
            }
        }),
    )
}

fn other_vendor() -> Value {
    vendor(
        "Other",
        json!({
            "machine_model_list": [{"name": "OTHER", "sub_path": "model.json"}],
            "machine_list": [entry("machine_hidden.json")]
        }),
        json!({
            "model.json": {"name": "OTHER", "nozzle_diameter": "0.4"},
            "machine_hidden.json": {
                "type": "machine", "name": "Other Hidden", "from": "system",
                "instantiation": "true", "printer_technology": "FFF",
                "printer_model": "OTHER", "printer_variant": "0.4",
                "nozzle_diameter": [0.4]
            }
        }),
    )
}

fn handle() -> PresetCatalogHandle {
    let mut handle = PresetCatalogHandle::new();
    handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap();
    handle
        .add_vendor(other_vendor().to_string().as_bytes())
        .unwrap();
    let user_sla = json!({
        "type": "machine", "name": "My SLA", "from": "User", "instantiation": "true",
        "version": "2.5.5.0", "printer_technology": "SLA",
        "printer_model": "ACME", "printer_variant": "0.4", "nozzle_diameter": [0.4]
    });
    handle
        .add_import(user_sla.to_string().as_bytes(), "my_sla.json")
        .unwrap();
    let installed = BTreeMap::from([(
        "Acme".to_owned(),
        BTreeMap::from([("ACME".to_owned(), BTreeSet::from(["0.4".to_owned()]))]),
    )]);
    handle.set_installed_printers(installed);
    handle
}

#[test]
fn dependency_choices_list_non_defaults_in_collection_order() {
    let handle = handle();
    assert_eq!(
        handle
            .dependency_choices(ProfileKind::Machine, Some("Acme FFF A"))
            .unwrap(),
        vec!["Acme FFF A", "Acme FFF B", "Other Hidden"]
    );
    assert_eq!(
        handle
            .dependency_choices(ProfileKind::Machine, Some("Acme SLA"))
            .unwrap(),
        vec!["Acme SLA", "My SLA"]
    );
    assert_eq!(
        handle
            .dependency_choices(ProfileKind::Process, Some("Acme FFF A"))
            .unwrap(),
        vec!["Acme FFF Process", "Acme Second Process"]
    );
}

#[test]
fn saving_writes_the_explicit_list_and_all_adds_the_active_printer() {
    let catalog = json!({"vendors": [acme_vendor()], "imports": []}).to_string();
    let explicit = ares_core::preset_save_as_with_options(
        &catalog,
        PresetRef {
            kind: "filament",
            name: "Acme PLA",
        },
        "Explicit Filament",
        &ConfigOverrides::from_json(br#"{"compatible_printers":["Acme FFF A","Acme SLA"]}"#)
            .unwrap(),
        &PresetSaveOptions {
            active_printer: Some("Acme FFF A".to_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&explicit).unwrap();
    assert_eq!(
        saved["compatible_printers"],
        json!(["Acme FFF A", "Acme SLA"])
    );

    let all = ares_core::preset_save_as_with_options(
        &catalog,
        PresetRef {
            kind: "filament",
            name: "Acme PLA",
        },
        "All Filament",
        &ConfigOverrides::default(),
        &PresetSaveOptions {
            active_printer: Some("Acme FFF A".to_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&all).unwrap();
    assert_eq!(saved["compatible_printers"], json!(["Acme FFF A"]));
}

#[test]
fn preset_compatible_reports_the_fit_boolean() {
    let handle = handle();
    assert!(handle.preset_compatible(
        ProfileKind::Filament,
        "Acme Limited",
        Some("Acme FFF B"),
        Some("Acme FFF Process")
    ));
    assert!(!handle.preset_compatible(
        ProfileKind::Filament,
        "Acme Limited",
        Some("Acme FFF A"),
        Some("Acme FFF Process")
    ));
}
