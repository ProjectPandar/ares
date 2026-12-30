//! WASM binding for `bed_assets`: selected printer model/texture/BBL flags.

use ares_wasm::PresetCatalog;
use serde_json::{Value, json};

#[test]
fn bed_assets_reports_system_model_and_custom_override() {
    let catalog = json!({
        "vendors": [{
            "id": "BBL",
            "index": {
                "name": "BBL",
                "machine_model_list": [{"name": "X1", "sub_path": "model.json"}],
                "machine_list": [{"sub_path": "machine.json"}]
            },
            "files": {
                "model.json": {"name": "X1", "model_id": "BL-P001", "nozzle_diameter": "0.4",
                               "bed_model": "bed.stl", "bed_texture": "logo.svg"},
                "machine.json": {"type": "machine", "name": "P1S", "from": "system", "instantiation": "true",
                                 "printer_model": "X1", "printer_variant": "0.4", "nozzle_diameter": ["0.4"],
                                 "printable_area": ["0x0", "256x0", "256x256", "0x256"]}
            }
        }],
        "imports": []
    });
    let catalog = PresetCatalog::from_json(catalog.to_string()).unwrap();
    let assets: Value = serde_json::from_str(&catalog.bed_assets("P1S", "{}").unwrap()).unwrap();
    assert_eq!(
        assets,
        json!({
            "model": {"kind": "vendor", "vendor": "BBL", "file": "bed.stl"},
            "texture": {"kind": "vendor", "vendor": "BBL", "file": "logo.svg"},
            "bedTypeLogo": true,
            "caliLines": true
        })
    );
    let custom: Value = serde_json::from_str(
        &catalog
            .bed_assets("P1S", r#"{"bed_custom_model":"custom.stl"}"#)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        custom["model"],
        json!({"kind": "custom", "value": "custom.stl"})
    );
    assert!(catalog.bed_assets("Missing", "{}").is_err());
}
