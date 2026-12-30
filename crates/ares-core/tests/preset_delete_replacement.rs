//! `Tab::select_preset("", true)` after deleting a preset, through the catalog handle with
//! real visibility: installed printers and filaments come from the handle's AppConfig state.

use std::collections::{BTreeMap, BTreeSet};

use ares_core::{InstalledPrinters, PresetCatalogHandle, ProfileKind};
use serde_json::json;

fn catalog() -> String {
    let machine = |name: &str, model: &str| {
        json!({
            "type": "machine", "name": name, "from": "system",
            "instantiation": "true", "printer_model": model, "printer_variant": "0.4",
            "nozzle_diameter": ["0.4"]
        })
    };
    let filament = |name: &str| {
        json!({
            "type": "filament", "name": name, "from": "system",
            "instantiation": "true", "filament_type": ["PLA"], "filament_id": name
        })
    };
    json!({
        "vendors": [{
            "id": "BBL",
            "index": {
                "name": "BBL",
                "machine_model_list": [
                    {"name": "Visible Model", "sub_path": "model-visible.json"},
                    {"name": "Hidden Model", "sub_path": "model-hidden.json"}
                ],
                "machine_list": [
                    {"sub_path": "a-visible.json"},
                    {"sub_path": "d-hidden.json"},
                    {"sub_path": "e-visible.json"}
                ],
                "process_list": [],
                "filament_list": [
                    {"sub_path": "generic.json"},
                    {"sub_path": "z-pla.json"}
                ]
            },
            "files": {
                "model-visible.json": {"name": "Visible Model", "nozzle_diameter": "0.4"},
                "model-hidden.json": {"name": "Hidden Model", "nozzle_diameter": "0.4"},
                "a-visible.json": machine("A Visible", "Visible Model"),
                "d-hidden.json": machine("D Hidden", "Hidden Model"),
                "e-visible.json": machine("E Visible", "Visible Model"),
                "generic.json": filament("Generic PLA"),
                "z-pla.json": filament("Z PLA")
            }
        }],
        "imports": [{"profiles": [
            {"type": "machine", "name": "C Root", "printer_settings_id": "C Root", "version": "2.5.5.0", "from": "User", "printer_model": "Visible Model", "printer_variant": "0.4", "nozzle_diameter": ["0.4"]},
            {"type": "machine", "name": "Z Child", "printer_settings_id": "Z Child", "version": "2.5.5.0", "from": "User", "inherits": "D Hidden"},
            {"type": "machine", "name": "Z Root", "printer_settings_id": "Z Root", "version": "2.5.5.0", "from": "User", "printer_model": "Visible Model", "printer_variant": "0.4", "nozzle_diameter": ["0.4"]},
            {"type": "filament", "name": "A Filament", "filament_settings_id": ["A Filament"], "version": "2.5.5.0", "from": "User", "filament_type": ["PLA"]}
        ]}]
    })
    .to_string()
}

fn handle() -> PresetCatalogHandle {
    let mut handle = PresetCatalogHandle::from_json(&catalog()).unwrap();
    let mut models = BTreeMap::new();
    models.insert(
        "Visible Model".to_owned(),
        BTreeSet::from(["0.4".to_owned()]),
    );
    handle.set_installed_printers(InstalledPrinters::from([("BBL".to_owned(), models)]));
    handle
}

#[test]
fn delete_replacement_skips_uninstalled_next_printer() {
    let handle = handle();
    assert_eq!(
        handle
            .delete_replacement(ProfileKind::Machine, "C Root", &[])
            .unwrap(),
        Some("E Visible".to_owned())
    );
}

#[test]
fn delete_replacement_hidden_parent_takes_first_visible_printer() {
    let handle = handle();
    assert_eq!(
        handle
            .delete_replacement(ProfileKind::Machine, "Z Child", &[])
            .unwrap(),
        Some("A Visible".to_owned())
    );
}

#[test]
fn delete_replacement_last_printer_takes_previous_visible() {
    let handle = handle();
    assert_eq!(
        handle
            .delete_replacement(ProfileKind::Machine, "Z Root", &[])
            .unwrap(),
        Some("Z Child".to_owned())
    );
}

#[test]
fn delete_replacement_orders_generic_filament_first() {
    let handle = handle();
    let installed = ["Generic PLA".to_owned(), "Z PLA".to_owned()];
    assert_eq!(
        handle
            .delete_replacement(ProfileKind::Filament, "A Filament", &installed)
            .unwrap(),
        Some("Z PLA".to_owned())
    );
}
