//! Opened project preset selection against the original window pictures.

use ares_core::{
    ConfigOverrides, LoadStrategy, OpenedOrigin, OpenedValue, Placement, PlaterSession,
    ProfileSliceRequest, import_three_mf,
};
use serde_json::json;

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
    }], "imports": []})
    .to_string()
}

async fn open(bytes: &[u8], name: &str) -> PlaterSession {
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let imported = import_three_mf(
        bytes,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        ProfileSliceRequest {
            filename: name,
            catalog_json: &catalog,
            selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
            plate: None,
            overrides: &overrides,
            placement: Placement::None,
        },
    )
    .await
    .unwrap();
    PlaterSession::from_import_with_presets(imported, name, &catalog, &[]).unwrap()
}

const P1: &[u8] =
    include_bytes!("../../../tests/parity/mixed-filament-runtime/physical-control.3mf");
const P2: &[u8] = include_bytes!("../../../tests/parity/opened-preset-selection/p2-no-list.3mf");
const P2_LIST: &[u8] = include_bytes!("../../../tests/parity/opened-preset-selection/p2-list.3mf");
const P3: &[u8] =
    include_bytes!("../../../tests/parity/opened-preset-selection/p3-missing-printer.3mf");

#[tokio::test]
async fn p1_untouched_system_presets() {
    let session = open(P1, "p1.3mf").await;
    let presets = session.opened_presets().unwrap();
    assert_eq!(presets.printer.name, "Bambu Lab X1 Carbon 0.4 nozzle");
    assert_eq!(presets.printer.origin, OpenedOrigin::System);
    assert!(!presets.printer.dirty);
    assert_eq!(presets.process.name, "0.20mm Standard @BBL X1C");
    assert!(!presets.process.dirty);
    assert!(presets.process.dirty_options.is_empty());
    assert_eq!(presets.filaments.len(), 3);
    assert_eq!(presets.filaments[0].name, "Bambu PLA Basic @BBL X1C");
    assert_eq!(presets.filaments[0].colour.as_deref(), Some("#F2754E"));
    assert!(!presets.filaments[0].dirty);
}

#[tokio::test]
async fn p2_without_list_ignores_project_layer_height() {
    let session = open(P2, "p2.3mf").await;
    let presets = session.opened_presets().unwrap();
    assert_eq!(presets.process.name, "0.20mm Standard @BBL X1C");
    assert!(!presets.process.dirty);
    assert!(presets.process.dirty_options.is_empty());
    assert_eq!(presets.filaments[0].name, "P2 PLA");
    assert_eq!(presets.filaments[0].origin, OpenedOrigin::ProjectEmbedded);
    assert!(presets.filaments[0].dirty);
    assert!(
        presets.filaments[0]
            .dirty_options
            .contains(&"nozzle_temperature".to_owned())
    );
}

#[tokio::test]
async fn p2_with_list_is_dirty_at_open() {
    let session = open(P2_LIST, "p2b.3mf").await;
    let presets = session.opened_presets().unwrap();
    assert_eq!(presets.process.name, "0.20mm Standard @BBL X1C");
    assert!(presets.process.dirty);
    assert_eq!(presets.process.dirty_options, ["layer_height"]);
    assert_eq!(
        presets.process.values.get("layer_height"),
        Some(&OpenedValue::Text("0.3".to_owned()))
    );
    assert_eq!(presets.filaments[0].name, "P2 PLA");
    assert_eq!(presets.filaments[0].colour.as_deref(), Some("#F2754E"));
    assert!(
        presets.filaments[0]
            .dirty_options
            .contains(&"nozzle_temperature".to_owned())
    );
    assert_eq!(
        presets.filaments[0].values.get("nozzle_temperature"),
        Some(&OpenedValue::List(vec![OpenedValue::Text(
            "220".to_owned()
        )]))
    );
}

#[tokio::test]
async fn p3_missing_printer_has_empty_filament_boxes() {
    let session = open(P3, "p3.3mf").await;
    let presets = session.opened_presets().unwrap();
    assert_eq!(
        presets.printer.name,
        "Bambu Lab Not Installed 0.4 nozzle(p3.3mf)"
    );
    assert_eq!(presets.process.name, "0.20mm Standard @BBL X1C");
    assert_eq!(presets.filaments.len(), 3);
    assert!(
        presets
            .filaments
            .iter()
            .all(|filament| !filament.compatible)
    );
    assert_eq!(presets.filaments[0].colour.as_deref(), Some("#F2754E"));
}
