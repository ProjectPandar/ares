//! Named preset drafts (`PresetBundle::full_fff_config` edited copy): an edit of preset A applies to
//! every slot that selected A and leaves slots using another preset unchanged.

use ares_core::{ConfigOverrides, PresetEdit, ProfileKind, ProfileSliceRequest, profile_settings};
use serde_json::{Value, json};

fn catalog() -> String {
    let machine = json!({
        "type": "machine", "name": "Acme A1 0.4 nozzle", "from": "system",
        "instantiation": "true", "printer_model": "A1", "printer_variant": "0.4",
        "nozzle_diameter": [0.4], "printable_area": ["0x0", "256x0", "256x256", "0x256"]
    });
    let process = json!({
        "type": "process", "name": "0.20mm Standard @A1", "from": "system",
        "instantiation": "true", "layer_height": "0.2"
    });
    let filament = |name: &str, temperature: &str| {
        json!({
            "type": "filament", "name": name, "from": "system",
            "instantiation": "true", "filament_diameter": [1.75],
            "nozzle_temperature": [temperature]
        })
    };
    let vendor = json!({
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "A1", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "filament.json"}]
        },
        "files": {
            "model.json": {"name": "A1", "nozzle_diameter": "0.4"},
            "machine.json": machine,
            "process.json": process,
            "filament.json": filament("Acme A", "200")
        }
    });
    let catalog = json!({"vendors": [vendor], "imports": [
        {"profiles": [filament("Acme A", "200"), filament("Acme B", "215")]}
    ]});
    catalog.to_string()
}

fn stl() -> Vec<u8> {
    b"solid square\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0.2\nvertex 0 1 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 -1 0.2\nvertex 1 0 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex -1 0 0.2\nvertex 0 -1 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 1 0.2\nvertex -1 0 0.2\nendloop\nendfacet\nendsolid square".to_vec()
}

#[tokio::test]
async fn edit_of_named_filament_preset_changes_only_its_slots() {
    let catalog_json = catalog();
    let selection = json!({
        "machine": "Acme A1 0.4 nozzle",
        "process": "0.20mm Standard @A1",
        "filaments": ["Acme A", "Acme B", "Acme A"]
    })
    .to_string();
    let edit = ConfigOverrides::from_json(br#"{"nozzle_temperature":["230"]}"#).unwrap();
    let overrides = ConfigOverrides::default().with_preset_edits(vec![PresetEdit {
        kind: ProfileKind::Filament,
        name: "Acme A".to_owned(),
        overrides: edit,
    }]);
    let request = ProfileSliceRequest {
        filename: "cube.stl",
        catalog_json: &catalog_json,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::Center,
    };
    let settings = profile_settings(stl(), request).await.unwrap();
    let settings = serde_json::to_value(settings).unwrap();
    let temperatures: Vec<&str> = settings["nozzle_temperature"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    assert_eq!(temperatures, ["230", "215", "230"]);

    let single = json!({
        "machine": "Acme A1 0.4 nozzle",
        "process": "0.20mm Standard @A1",
        "filaments": ["Acme A"]
    })
    .to_string();
    let request = ProfileSliceRequest {
        selection_json: &single,
        ..request
    };
    let settings = profile_settings(stl(), request).await.unwrap();
    let settings = serde_json::to_value(settings).unwrap();
    assert_eq!(settings["nozzle_temperature"], json!(["230"]));
}

fn _assert_value(_: Value) {}
