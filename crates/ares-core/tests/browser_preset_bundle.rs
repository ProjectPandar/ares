use ares_core::{
    FilamentSlotState, PresetCatalogHandle, ProfileKind, load_preset_bundle,
    load_preset_bundle_from_handle, parse_preset_bundle, process_config,
};
use serde_json::{Value, json};

fn vendor(name: &str, lists: Value, files: Value) -> String {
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
    json!({"id": name, "index": index, "files": files}).to_string()
}

fn library() -> String {
    vendor(
        "OrcaFilamentLibrary",
        json!({"filament_list": [{"sub_path": "lib_base.json"}]}),
        json!({"lib_base.json": {
            "type": "filament", "name": "fdm_filament_common", "instantiation": "false"
        }}),
    )
}

fn acme() -> String {
    vendor(
        "Acme",
        json!({
            "machine_model_list": [{"name": "ACME", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine_base.json"}, {"sub_path": "machine_m1.json"}],
            "process_list": [{"sub_path": "process_base.json"}, {"sub_path": "process_std.json"}],
            "filament_list": [{"sub_path": "filament_pla.json"}]
        }),
        json!({
            "model.json": {"name": "ACME", "nozzle_diameter": "0.4"},
            "machine_base.json": {
                "type": "machine", "name": "fdm_acme_common", "instantiation": "false",
                "printer_model": "ACME", "printer_notes": "ACME"
            },
            "machine_m1.json": {
                "type": "machine", "name": "AcmeM1", "inherits": "fdm_acme_common",
                "from": "system", "instantiation": "true", "printer_model": "ACME",
                "printer_variant": "0.4", "nozzle_diameter": [0.4]
            },
            "process_base.json": {
                "type": "process", "name": "fdm_process_common", "instantiation": "false"
            },
            "process_std.json": {
                "type": "process", "name": "0.20mm Standard @AcmeM1",
                "inherits": "fdm_process_common", "from": "system",
                "instantiation": "true", "layer_height": "0.2"
            },
            "filament_pla.json": {
                "type": "filament", "name": "Acme PLA", "inherits": "fdm_filament_common",
                "from": "system", "instantiation": "true", "filament_diameter": [1.75]
            }
        }),
    )
}

fn queries(handle: &PresetCatalogHandle) -> Value {
    json!({
        "printers": handle.printers(),
        "filter": serde_json::to_value(handle.filter_compatible("AcmeM1", Some("0.20mm Standard @AcmeM1")).unwrap()).unwrap(),
        "compatible_print": handle.compatible_print("AcmeM1", None).unwrap(),
        "installed": handle.installed_filaments(&[]).unwrap(),
        "values_machine": serde_json::to_value(handle.preset_values(ProfileKind::Machine, &["AcmeM1".to_owned()], &["nozzle_diameter", "printer_model"]).unwrap()).unwrap(),
        "values_filament": serde_json::to_value(handle.preset_values(ProfileKind::Filament, &["Acme PLA".to_owned()], &["filament_type"]).unwrap()).unwrap(),
        "select": handle.select_compatible_filaments(("AcmeM1", Some("0.20mm Standard @AcmeM1")), &["Acme PLA".to_owned()], &[]).unwrap(),
        "normalize": handle.normalize_filament_slots("AcmeM1", FilamentSlotState { filaments: vec!["Acme PLA".to_owned()], ..Default::default() }).unwrap(),
    })
}

#[test]
fn handle_incremental_import_matches_fresh_catalog_and_loaded_collection() {
    let lib = library();
    let acme_vendor = acme();
    let import = br#"{
        "type": "process", "name": "Imported Process", "version": "2.5.0",
        "from": "User", "instantiation": "true",
        "print_settings_id": "Imported Process", "layer_height": "0.25",
        "compatible_printers": ["AcmeM1"]
    }"#;
    let bundle = parse_preset_bundle(import, "imported.json").unwrap();
    let bundle_json = serde_json::to_string(&bundle).unwrap();
    let initial_json = format!(r#"{{"vendors":[{lib},{acme_vendor}],"imports":[]}}"#);
    let updated_json = format!(r#"{{"vendors":[{lib},{acme_vendor}],"imports":[{bundle_json}]}}"#);
    let fresh_transport = format!("{updated_json}\n");
    let mut handle = PresetCatalogHandle::new();
    handle.add_vendor(lib.as_bytes()).unwrap();
    handle.add_vendor(acme_vendor.as_bytes()).unwrap();
    load_preset_bundle_from_handle(&handle, &initial_json).unwrap();
    let before =
        serde_json::to_value(process_config(&initial_json, "0.20mm Standard @AcmeM1").unwrap())
            .unwrap();
    handle.add_import_bundle(bundle).unwrap();
    load_preset_bundle_from_handle(&handle, &updated_json).unwrap();
    let fresh = PresetCatalogHandle::from_json(&fresh_transport).unwrap();
    assert_eq!(queries(&handle), queries(&fresh));
    let incremental = process_config(&updated_json, "Imported Process").unwrap();
    load_preset_bundle(&fresh_transport).unwrap();
    let full = process_config(&fresh_transport, "Imported Process").unwrap();
    assert_eq!(
        serde_json::to_value(&incremental).unwrap(),
        serde_json::to_value(&full).unwrap()
    );
    assert_eq!(
        serde_json::to_value(process_config(&updated_json, "0.20mm Standard @AcmeM1").unwrap())
            .unwrap(),
        before
    );
}
