//! `PresetCatalogHandle::printers()` and the processed profile-entry variant:
//! selectable printer listing (`PresetComboBoxes.cpp:1170-1186` visibility,
//! `Preset.cpp:1663` load-time instantiation) and
//! `slice_with_profiles_processed` sharing the `record_moves` path
//! (`project_slice.rs slice_source`).

use serde_json::{Value, json};

fn vendor(name: &str, lists: Value, files: Value) -> Value {
    let mut index = json!({"name": name});
    for key in ["machine_model_list", "machine_list", "filament_list"] {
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
            "machine_model_list": [{"name": "A1", "sub_path": "model.json"}],
            "machine_list": [
                entry("machine_template.json"),
                entry("machine_base.json"),
                entry("machine_a1.json")
            ],
            "filament_list": [entry("filament_base.json"), entry("filament_pla.json")]
        }),
        json!({
            "model.json": {"name": "A1", "nozzle_diameter": "0.4;0.6"},
            "machine_template.json": {
                "type": "machine", "name": "fdm_acme_common",
                "instantiation": "false", "printer_model": "ACME"
            },
            "machine_base.json": {
                "type": "machine", "name": "fdm_acme_a1_base", "instantiation": "false"
            },
            "machine_a1.json": {
                "type": "machine", "name": "Acme A1 0.4 nozzle",
                "inherits": "fdm_acme_a1_base", "from": "system",
                "instantiation": "true", "printer_model": "A1",
                "printer_variant": "0.4", "nozzle_diameter": [0.4]
            },
            "filament_base.json": {
                "type": "filament", "name": "fdm_filament_common", "instantiation": "false"
            },
            "filament_pla.json": {
                "type": "filament", "name": "Acme PLA", "inherits": "fdm_filament_common",
                "instantiation": "true", "filament_diameter": [1.75]
            }
        }),
    )
}

fn bbl_vendor() -> Value {
    vendor(
        "BBL",
        json!({
            "machine_model_list": [{"name": "X1C", "sub_path": "model.json"}],
            "machine_list": [entry("machine_x1c.json")]
        }),
        json!({
            "model.json": {"name": "X1C", "nozzle_diameter": "0.4"},
            "machine_x1c.json": {
                "type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle",
                "from": "system", "instantiation": "true", "printer_model": "X1C",
                "printer_variant": "0.4", "nozzle_diameter": [0.4]
            }
        }),
    )
}

#[test]
fn printers_lists_selectable_machines_grouped_by_vendor() {
    // PresetComboBoxes.cpp:1170-1186 iterates the collection in load order
    // and skips invisible presets; load-time visibility is
    // `instantiation != "false"` (Preset.cpp:1663), and printers with
    // unresolvable imported parents stay out of the collection (Preset.cpp:1685-1691).
    let mut handle = ares_core::PresetCatalogHandle::new();
    handle
        .add_vendor(acme_vendor().to_string().as_bytes())
        .unwrap();
    handle
        .add_vendor(bbl_vendor().to_string().as_bytes())
        .unwrap();
    let import = json!({
        "type": "machine", "name": "My A1", "inherits": "Acme A1 0.4 nozzle",
        "from": "User", "instantiation": "true", "version": "1.9.0.0",
        "printer_model": "A1", "printer_variant": "0.8"
    });
    handle
        .add_import(import.to_string().as_bytes(), "my_a1.json")
        .unwrap();
    let orphan = json!({
        "type": "machine", "name": "My Missing Printer", "inherits": "Missing Base",
        "from": "User", "instantiation": "true", "version": "1.9.0.0"
    });
    handle
        .add_import(orphan.to_string().as_bytes(), "missing.json")
        .unwrap();

    let printers: Vec<Value> = handle
        .printers()
        .iter()
        .map(|printer| {
            json!({
                "vendor": printer.vendor,
                "name": printer.name,
                "printer_model": printer.printer_model,
                "printer_variant": printer.printer_variant,
            })
        })
        .collect();

    assert_eq!(
        printers,
        vec![
            json!({
                "vendor": "Acme", "name": "Acme A1 0.4 nozzle",
                "printer_model": "A1", "printer_variant": "0.4"
            }),
            json!({
                "vendor": "BBL", "name": "Bambu Lab X1 Carbon 0.4 nozzle",
                "printer_model": "X1C", "printer_variant": "0.4"
            }),
            json!({
                "vendor": "user", "name": "My A1",
                "printer_model": "A1", "printer_variant": "0.8"
            }),
        ],
        "templates, missing-parent printers, and load order"
    );
}

#[test]
fn printers_do_not_resolve_vendor_parents_from_user_imports() {
    let mut handle = ares_core::PresetCatalogHandle::new();
    let parent = json!({
        "type": "machine", "name": "fdm_missing_base", "instantiation": "true",
        "version": "1.9.0.0"
    });
    handle
        .add_import(parent.to_string().as_bytes(), "missing_base.json")
        .unwrap();
    let mut vendor = acme_vendor();
    vendor["files"]["machine_a1.json"]["inherits"] = "fdm_missing_base".into();
    // PresetBundle.cpp:7794–7825: imported printers are not vendor parents.
    assert!(matches!(
        handle.add_vendor(vendor.to_string().as_bytes()),
        Err(ares_core::SliceError::InvalidPresetFile(message))
            if message.text().contains("fdm_missing_base")
    ));
}
