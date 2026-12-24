//! Stateful PresetCatalog handle:
//! `PresetCollection::load_presets` (`Preset.cpp:1685-1691`) and
//! `PresetBundle::import_json_presets` (`PresetBundle.cpp:1521-1525`) skip a
//! preset whose non-empty `inherits` cannot be resolved; the handle mirrors
//! that by keeping such presets invisible to filtering while reporting them
//! as structured missing parents.

use ares_core::{PresetCatalogHandle, filter_compatible_presets};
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

/// A machine vendor plus a filament child inheriting the base library.
fn acme_vendor() -> Value {
    vendor(
        "Acme",
        json!({
            "machine_model_list": [{"name": "ACME", "sub_path": "model.json"}],
            "machine_list": [entry("machine_base.json"), entry("machine_m1.json")],
            "process_list": [entry("process_base.json"), entry("process_std.json")],
            "filament_list": [entry("filament_pla.json")]
        }),
        json!({
            "model.json": {"name": "ACME", "nozzle_diameter": "0.4"},
            "machine_base.json": {
                "type": "machine", "name": "fdm_acme_common", "instantiation": "false",
                "printer_model": "ACME", "printer_notes": "ACME"
            },
            "machine_m1.json": {
                "type": "machine", "name": "AcmeM1", "inherits": "fdm_acme_common",
                "from": "system", "instantiation": "true",
                "printer_model": "ACME", "printer_variant": "0.4", "nozzle_diameter": [0.4]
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

fn library_vendor() -> Value {
    vendor(
        "OrcaFilamentLibrary",
        json!({"filament_list": [entry("lib_base.json")]}),
        json!({
            "lib_base.json": {
                "type": "filament", "name": "fdm_filament_common",
                "instantiation": "false"
            }
        }),
    )
}

fn to_value(result: ares_core::FilteredPresets) -> Value {
    serde_json::to_value(result).unwrap()
}

#[test]
fn handle_matches_one_shot_catalog_filtering() {
    let mut handle = PresetCatalogHandle::new();
    handle
        .add_vendor(library_vendor().to_string().as_bytes())
        .unwrap();
    handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap();
    let via_handle = to_value(
        handle
            .filter_compatible("AcmeM1", Some("0.20mm Standard @AcmeM1"))
            .unwrap(),
    );

    let catalog = json!({
        "vendors": [library_vendor(), acme_vendor()],
        "imports": [],
    });
    let via_one_shot = to_value(
        filter_compatible_presets(
            &catalog.to_string(),
            "AcmeM1",
            Some("0.20mm Standard @AcmeM1"),
        )
        .unwrap(),
    );

    assert_eq!(via_handle, via_one_shot);
    assert!(
        via_handle["missing_parents"].as_array().unwrap().is_empty(),
        "{via_handle}"
    );
    assert!(
        via_handle["filaments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "Acme PLA"),
        "{via_handle}"
    );
}

#[test]
fn handle_rejects_a_vendor_until_its_library_is_loaded() {
    let mut handle = PresetCatalogHandle::new();
    let error = handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap_err();
    assert!(error.to_string().contains("fdm_filament_common"), "{error}");
    assert!(handle.printers().is_empty());

    handle
        .add_vendor(library_vendor().to_string().as_bytes())
        .unwrap();
    handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap();
    let resolved = to_value(handle.filter_compatible("AcmeM1", None).unwrap());
    assert!(
        resolved["missing_parents"].as_array().unwrap().is_empty(),
        "{resolved}"
    );
    assert!(
        resolved["filaments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "Acme PLA"),
        "{resolved}"
    );
}

#[test]
fn one_shot_catalog_rejects_a_vendor_with_a_missing_parent() {
    let catalog = json!({
        "vendors": [acme_vendor()],
        "imports": [],
    });
    assert!(matches!(
        filter_compatible_presets(&catalog.to_string(), "AcmeM1", None),
        Err(ares_core::SliceError::InvalidPresetFile(message))
            if message.text().contains("fdm_filament_common")
    ));
}

#[test]
fn filament_keeps_the_parent_visible_at_install_time() {
    use ares_core::ProfileKind;

    let mut library = library_vendor();
    library["files"]["lib_base.json"]["nozzle_temperature"] = "231".into();
    for (local_position, expected_temperature) in [(0, "219"), (1, "231")] {
        let mut vendor = acme_vendor();
        let local_path = "local_filament_base.json";
        vendor["files"][local_path] = json!({
            "type": "filament", "name": "fdm_filament_common", "instantiation": "false",
            "nozzle_temperature": "219"
        });
        vendor["index"]["filament_list"]
            .as_array_mut()
            .unwrap()
            .insert(local_position, entry(local_path));
        let mut handle = PresetCatalogHandle::new();
        handle.add_vendor(library.to_string().as_bytes()).unwrap();
        handle.add_vendor(vendor.to_string().as_bytes()).unwrap();
        let value = handle
            .preset_values(
                ProfileKind::Filament,
                &["Acme PLA".to_owned()],
                &["nozzle_temperature"],
            )
            .unwrap();
        assert_eq!(
            serde_json::to_value(value).unwrap(),
            json!([{"nozzle_temperature": expected_temperature}]),
            "local row at {local_position}"
        );
    }
}

#[test]
fn incremental_catalog_rejects_a_forward_machine_parent() {
    let mut vendor = acme_vendor();
    vendor["index"]["machine_list"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    let mut handle = PresetCatalogHandle::new();
    handle
        .add_vendor(library_vendor().to_string().as_bytes())
        .unwrap();
    assert!(matches!(
        handle.add_vendor(vendor.to_string().as_bytes()),
        Err(ares_core::SliceError::InvalidPresetFile(message))
            if message.text().contains("fdm_acme_common")
    ));
    handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap();
    assert_eq!(handle.printers()[0].name, "AcmeM1");
}

#[test]
fn handle_imports_bundles_into_the_user_scope() {
    let mut handle = PresetCatalogHandle::new();
    handle
        .add_vendor(library_vendor().to_string().as_bytes())
        .unwrap();
    handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap();

    let bundle = json!({
        "type": "filament", "name": "User PETG", "inherits": "fdm_filament_common",
        "from": "User", "instantiation": "true", "version": "1.9.0.0",
        "filament_settings_id": "GFPU1", "filament_diameter": [1.75]
    });
    handle
        .add_import(bundle.to_string().as_bytes(), "user_petg.json")
        .unwrap();

    let filtered = to_value(handle.filter_compatible("AcmeM1", None).unwrap());
    assert!(
        filtered["filaments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "User PETG"),
        "{filtered}"
    );
}
