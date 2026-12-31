//! Dependency dialog candidates (`Tab.cpp:8663-8682`): every non-default preset of
//! the kind in collection order, with printers filtered to the active technology.

use ares_core::{PresetCatalogHandle, ProfileKind};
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
            ]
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
}

#[test]
fn dependency_choices_list_non_defaults_in_collection_order() {
    let handle = handle();
    assert_eq!(
        handle
            .dependency_choices(ProfileKind::Machine, Some("Acme FFF A"))
            .unwrap(),
        vec!["Acme FFF A", "Acme FFF B"]
    );
    assert_eq!(
        handle
            .dependency_choices(ProfileKind::Machine, Some("Acme SLA"))
            .unwrap(),
        vec!["Acme SLA"]
    );
    assert_eq!(
        handle
            .dependency_choices(ProfileKind::Process, Some("Acme FFF A"))
            .unwrap(),
        vec!["Acme FFF Process", "Acme Second Process"]
    );
}
