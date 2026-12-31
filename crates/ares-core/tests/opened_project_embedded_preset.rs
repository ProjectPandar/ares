//! The page installs the project's own preset text (7 keys of P2 PLA), not the completed preset.

use std::io::Read;

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlaterSession, ProfileSliceRequest, import_three_mf,
};
use serde_json::{Value, json};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/opened-preset-selection/p2-list.3mf");

fn catalog() -> String {
    json!({"vendors": [{
        "id": "BBL",
        "index": {
            "name": "BBL",
            "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "filament.json"}]
        },
        "files": {
            "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
            "printer.json": {"type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "system", "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
            "process.json": {"type": "process", "name": "0.20mm Standard @BBL X1C", "from": "system", "instantiation": "true", "layer_height": "0.2"},
            "filament.json": {"type": "filament", "name": "Bambu PLA Basic @BBL X1C", "from": "system", "instantiation": "true", "filament_type": ["PLA"], "compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"]}
        }
    }], "imports": []}).to_string()
}

#[tokio::test]
async fn opened_project_installs_the_project_own_preset_text() {
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let imported = import_three_mf(
        PROJECT,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        ProfileSliceRequest {
            filename: "p2.3mf",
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
        PlaterSession::from_import_with_presets(imported, "p2.3mf", &catalog, &[]).unwrap();
    let presets = session.opened_presets().unwrap();
    let document = presets
        .documents
        .iter()
        .find(|document| document.name == "P2 PLA")
        .unwrap();
    let installed: Value = serde_json::from_str(&document.document).unwrap();
    let raw: Value = serde_json::from_slice(
        &zip::ZipArchive::new(std::io::Cursor::new(PROJECT))
            .unwrap()
            .by_name("Metadata/filament_settings_1.config")
            .unwrap()
            .bytes()
            .collect::<Result<Vec<_>, _>>()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(installed, raw);
}
