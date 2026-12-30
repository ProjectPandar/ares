//! A project's own presets are in the preset lists before the project's config selects from them
//! (`Plater.cpp:9460, 9642`). The 2.5.5 window opens `p2-no-list.3mf` with "* P2 PLA" in the first slot.

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlaterSession, ProfileSliceRequest, import_three_mf,
};
use serde_json::{Value, json};

const PROJECT: &[u8] =
    include_bytes!("../../../tests/parity/opened-preset-selection/p2-no-list.3mf");

fn catalog(filament: Value) -> String {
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
            "filament.json": filament
        }
    }], "imports": []})
    .to_string()
}

async fn filament_names(filament: Value) -> Vec<String> {
    let catalog = catalog(filament);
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
    let project = &session.project().settings().project;
    project.preset.filament_settings_id.0.clone()
}

#[tokio::test]
async fn an_opened_project_selects_its_own_preset() {
    let names = filament_names(json!({
        "type": "filament", "name": "Bambu PLA Basic @BBL X1C", "from": "system",
        "instantiation": "true", "filament_type": ["PLA"]
    }))
    .await;
    assert_eq!(
        names,
        [
            "P2 PLA",
            "Bambu PLA Basic @BBL X1C",
            "Bambu PLA Basic @BBL X1C"
        ]
    );
}

/// `find_preset_renamed` (`Preset.hpp:1075-1080`) resolves an old name after the project's presets moved the list.
#[tokio::test]
async fn a_renamed_preset_is_found_next_to_the_presets_of_the_project() {
    let names = filament_names(json!({
        "type": "filament", "name": "Zeta PLA", "renamed_from": "Bambu PLA Basic @BBL X1C",
        "from": "system", "instantiation": "true", "filament_type": ["PLA"]
    }))
    .await;
    assert_eq!(names, ["P2 PLA", "Zeta PLA", "Zeta PLA"]);
}
