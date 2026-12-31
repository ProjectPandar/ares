//! Opened library filament compatibility excludes printers claimed by a concrete vendor.

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, LoadStrategy, OpenedOrigin, Placement, PlaterSession, ProfileSliceRequest,
    import_three_mf,
};
use serde_json::{Value, json};

const PROJECT: &[u8] =
    include_bytes!("../../../tests/parity/opened-preset-selection/p2-no-list.3mf");

fn vendor(name: &str, lists: Value, files: Value) -> Value {
    let mut index = json!({"name": name});
    for key in [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ] {
        if let Some(value) = lists.get(key) {
            index[key] = value.clone();
        }
    }
    json!({"id": name, "index": index, "files": files})
}

fn catalog(own: bool, claim: bool) -> String {
    let vendors = vec![
        vendor(
            "OrcaFilamentLibrary",
            json!({"filament_list": [{"sub_path": "base.json"}, {"sub_path": "generic.json"}]}),
            json!({
                "base.json": {"type": "filament", "name": "fdm_filament_pla", "instantiation": "false", "filament_id": "GFL00"},
                "generic.json": {"type": "filament", "name": "Generic PLA @System", "inherits": "fdm_filament_pla", "from": "system", "instantiation": "true", "filament_id": "GFL01", "compatible_printers": []}
            }),
        ),
        vendor(
            "BBL",
            json!({
                "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
                "machine_list": [{"sub_path": "printer.json"}],
                "process_list": [{"sub_path": "process.json"}],
                "filament_list": if claim { json!([{"sub_path": "filament.json"}]) } else { json!([]) }
            }),
            json!({
                "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
                "printer.json": {"type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "system", "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
                "process.json": {"type": "process", "name": "0.20mm Standard @BBL X1C", "from": "system", "instantiation": "true", "layer_height": "0.2"},
                "filament.json": {"type": "filament", "name": "Generic PLA @BBL X1C", "inherits": "fdm_filament_pla", "from": "system", "instantiation": "true", "filament_id": "BBL01", "compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"]}
            }),
        ),
    ];
    let imports = if own {
        json!([{"profiles": [{"type": "machine", "name": "My X1C", "inherits": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "User", "instantiation": "true", "version": "1.9.0.0", "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"]}]}])
    } else {
        json!([])
    };
    json!({"vendors": vendors, "imports": imports}).to_string()
}

fn set_filament_name(value: &mut Value, from: &str, to: &str) {
    let Some(names) = value
        .get_mut("filament_settings_id")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for name in names {
        if name.as_str() == Some(from) {
            *name = json!(to);
        }
    }
}

fn set_inherits_parent(value: &mut Value, parent: &str) {
    if let Some(last) = value
        .get_mut("inherits_group")
        .and_then(Value::as_array_mut)
        .and_then(|group| group.last_mut())
    {
        *last = json!(parent);
    }
}

fn project(replacements: &[(&str, &str)], own: bool) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            for (from, to) in replacements {
                set_filament_name(&mut value, from, to);
            }
            if own {
                value["printer_settings_id"] = json!("My X1C");
                set_inherits_parent(&mut value, "Bambu Lab X1 Carbon 0.4 nozzle");
            }
            bytes = serde_json::to_vec(&value).unwrap();
        }
        out.start_file(
            entry.name().to_owned(),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

async fn filaments(
    own: bool,
    claim: bool,
    replacements: &[(&str, &str)],
) -> ares_core::OpenedPresets {
    let bytes = project(replacements, own);
    let catalog = catalog(own, claim);
    let overrides = ConfigOverrides::default();
    let imported = import_three_mf(
        &bytes,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        ProfileSliceRequest {
            filename: "p.3mf",
            catalog_json: &catalog,
            selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
            plate: None,
            overrides: &overrides,
            placement: Placement::None,
        },
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "p.3mf", &catalog, &[]).unwrap();
    session.opened_presets().unwrap()
}

#[tokio::test]
async fn library_filament_claimed_for_system_printer_is_not_compatible() {
    let presets = filaments(false, true, &[("P2 PLA", "Generic PLA @System")]).await;
    assert_eq!(presets.filaments[0].name, "Generic PLA @System");
    assert_eq!(presets.filaments[0].origin, OpenedOrigin::System);
    assert!(!presets.filaments[0].compatible);
}

#[tokio::test]
async fn library_filament_claimed_for_parent_of_own_printer_is_not_compatible() {
    let presets = filaments(true, true, &[("P2 PLA", "Generic PLA @System")]).await;
    assert_eq!(presets.printer.name, "My X1C");
    assert_eq!(presets.filaments[0].name, "Generic PLA @System");
    assert!(
        !presets.filaments[0].compatible,
        "origin={:?} inherits={:?} values_inherits={:?}",
        presets.printer.origin,
        presets.printer.inherits,
        presets.printer.values.get("inherits")
    );
}

#[tokio::test]
async fn unclaimed_library_filament_is_compatible() {
    let presets = filaments(false, false, &[("P2 PLA", "Generic PLA @System")]).await;
    assert_eq!(presets.filaments[0].name, "Generic PLA @System");
    assert!(presets.filaments[0].compatible);
}
