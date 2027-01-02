//! The page installs the project's own preset text (7 keys of P2 PLA), not the completed preset.

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, GuiProfileSliceRequest, LoadStrategy, Placement, PlaterSession,
    ProfileSliceRequest, import_three_mf, profile_settings,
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
            "filament.json": {"type": "filament", "name": "Bambu PLA Basic @BBL X1C", "from": "system", "instantiation": "true", "filament_type": ["PLA"], "filament_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow"], "nozzle_temperature": ["220", "220"], "compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"]}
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
    let mut bytes = Vec::new();
    zip::ZipArchive::new(std::io::Cursor::new(PROJECT))
        .unwrap()
        .by_name("Metadata/filament_settings_1.config")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let raw: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(installed, raw);
}

const WINDOW: &[u8] =
    include_bytes!("../../../tests/parity/opened-preset-selection/p2open-window.3mf");

fn member_json(bytes: &[u8], name: &str) -> Value {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut entry = archive.by_name(name).unwrap();
    let mut document = String::new();
    entry.read_to_string(&mut document).unwrap();
    serde_json::from_str(&document).unwrap()
}

#[tokio::test]
async fn opened_project_saves_its_embedded_filament_as_a_difference() {
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let request = || ProfileSliceRequest {
        filename: "p2-list.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = import_three_mf(
        PROJECT,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        request(),
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "p2-list.3mf", &catalog, &[]).unwrap();
    let mut saved_catalog: Value = serde_json::from_str(&catalog).unwrap();
    saved_catalog["vendors"][0]["index"]["filament_list"]
        .as_array_mut()
        .unwrap()
        .push(json!({"sub_path": "p2.json"}));
    saved_catalog["vendors"][0]["files"]["p2.json"] = json!({
        "type": "filament", "name": "P2 PLA", "from": "project",
        "inherits": "Bambu PLA Basic @BBL X1C", "filament_settings_id": ["P2 PLA"],
        "filament_type": ["PLA"], "nozzle_temperature": ["210"], "version": "2.5.5.0"
    });
    let saved_catalog = saved_catalog.to_string();
    let saved = session
        .save_project_with_profiles(GuiProfileSliceRequest(ProfileSliceRequest {
            catalog_json: &saved_catalog,
            ..request()
        }))
        .unwrap();
    assert_eq!(
        member_json(&saved, "Metadata/filament_settings_1.config"),
        member_json(WINDOW, "Metadata/filament_settings_1.config")
    );
}

#[tokio::test]
async fn opening_a_project_replaces_the_former_projects_embedded_preset() {
    let mut value: Value = serde_json::from_str(&catalog()).unwrap();
    value["vendors"][0]["index"]["filament_list"]
        .as_array_mut()
        .unwrap()
        .push(json!({"sub_path": "p2.json"}));
    value["vendors"][0]["files"]["p2.json"] = json!({
        "type": "filament", "name": "P2 PLA", "from": "project",
        "inherits": "Bambu PLA Basic @BBL X1C", "filament_settings_id": ["P2 PLA"],
        "filament_type": ["PLA"], "nozzle_temperature": ["205"], "version": "2.5.5.0"
    });
    let catalog = value.to_string();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "p2-list.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = import_three_mf(
        PROJECT,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        request,
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "p2-list.3mf", &catalog, &[]).unwrap();
    let presets = session.opened_presets().unwrap();
    let document = presets
        .documents
        .iter()
        .find(|document| document.name == "P2 PLA")
        .unwrap();
    let saved: Value = serde_json::from_str(&document.document).unwrap();
    assert_eq!(saved["nozzle_temperature"], json!(["210"]));
}

#[tokio::test]
async fn an_embedded_preset_text_saying_user_stays_project_embedded() {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/filament_settings_1.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            value["from"] = json!("User");
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    let project = output.finish().unwrap().into_inner();
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "p2-list.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = import_three_mf(
        &project,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        request,
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "p2-list.3mf", &catalog, &[]).unwrap();
    let presets = session.opened_presets().unwrap();
    let document = presets
        .documents
        .iter()
        .find(|document| document.name == "P2 PLA")
        .unwrap();
    assert_eq!(document.origin, ares_core::OpenedOrigin::ProjectEmbedded);
    let saved: Value = serde_json::from_str(&document.document).unwrap();
    assert_eq!(saved["from"], json!("project"));
}

#[tokio::test]
async fn opened_selection_keeps_the_project_options() {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            value["curr_bed_type"] = json!("High Temp Plate");
            value["extruder_nozzle_stats"] = json!(["Standard#1", "High Flow#1"]);
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    let project = output.finish().unwrap().into_inner();
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let request = || ProfileSliceRequest {
        filename: "p2-list.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = import_three_mf(
        &project,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        request(),
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "p2-list.3mf", &catalog, &[]).unwrap();
    let saved = session
        .save_project_with_profiles(GuiProfileSliceRequest(request()))
        .unwrap();
    let config = member_json(&saved, "Metadata/project_settings.config");
    assert_eq!(config["curr_bed_type"], json!("High Temp Plate"));
    assert_eq!(
        config["extruder_nozzle_stats"],
        json!(["Standard#1", "High Flow#1"])
    );
}

async fn both_route_configs(bytes: &[u8], name: &str) -> (Value, Value) {
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let from_project = || ProfileSliceRequest {
        filename: name,
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = import_three_mf(
        bytes,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        from_project(),
    )
    .await
    .unwrap();
    let session = PlaterSession::from_import_with_presets(imported, name, &catalog, &[]).unwrap();
    let presets = session.opened_presets().unwrap();
    let opened = serde_json::to_value(
        session
            .profile_settings(GuiProfileSliceRequest(from_project()))
            .await
            .unwrap(),
    )
    .unwrap();
    let selection = json!({
        "machine": presets.printer.name,
        "process": presets.process.name,
        "filaments": presets.filaments.iter().map(|filament| filament.name.clone()).collect::<Vec<_>>(),
    })
    .to_string();
    let chosen = serde_json::to_value(
        session
            .profile_settings(GuiProfileSliceRequest(ProfileSliceRequest {
                selection_json: &selection,
                ..from_project()
            }))
            .await
            .unwrap(),
    )
    .unwrap();
    (opened, chosen)
}

#[tokio::test]
async fn opened_projects_compose_the_same_config_on_both_routes() {
    const P3: &[u8] =
        include_bytes!("../../../tests/parity/opened-preset-selection/p3-missing-printer.3mf");
    let p2_no_list: &[u8] =
        include_bytes!("../../../tests/parity/opened-preset-selection/p2-no-list.3mf");
    for (bytes, name) in [
        (PROJECT, "p2-list.3mf"),
        (p2_no_list, "p2-no-list.3mf"),
        (P3, "p3.3mf"),
    ] {
        let (opened, chosen) = both_route_configs(bytes, name).await;
        let (Some(left), Some(right)) = (opened.as_object(), chosen.as_object()) else {
            panic!("profile settings are not objects");
        };
        let keys: std::collections::BTreeSet<&String> = left.keys().chain(right.keys()).collect();
        let differing: Vec<String> = keys
            .into_iter()
            .filter(|key| left.get(*key) != right.get(*key))
            .map(|key| {
                format!(
                    "{key}: opened={:?} chosen={:?}",
                    left.get(key),
                    right.get(key)
                )
            })
            .collect();
        assert!(
            differing.is_empty(),
            "{name}: {:#?}",
            &differing[..differing.len().min(20)]
        );
    }
}

#[tokio::test]
async fn a_complete_process_with_a_missing_parent_composes_without_its_parent() {
    let catalog = json!({"vendors": [{
        "id": "Acme",
        "index": {"name": "Acme", "machine_model_list": [{"name": "A1", "sub_path": "model.json"}], "machine_list": [{"sub_path": "machine.json"}], "process_list": [{"sub_path": "process.json"}], "filament_list": [{"sub_path": "filament.json"}]},
        "files": {
            "model.json": {"name": "A1", "nozzle_diameter": "0.4"},
            "machine.json": {"type": "machine", "name": "Acme A1 0.4 nozzle", "from": "system", "instantiation": "true", "printer_model": "A1", "printer_variant": "0.4", "nozzle_diameter": [0.4], "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
            "process.json": {"type": "process", "name": "Acme Fine", "from": "system", "instantiation": "true", "layer_height": "0.2"},
            "filament.json": {"type": "filament", "name": "Acme PLA", "from": "system", "instantiation": "true", "filament_diameter": [1.75]}
        }
    }], "imports": [{"profiles": [{"type": "process", "name": "Complete Process", "from": "User", "complete": true, "inherits": "Missing Parent", "print_settings_id": ["Complete Process"], "layer_height": "0.25"}]}]}).to_string();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "cube.stl",
        catalog_json: &catalog,
        selection_json: r#"{"machine":"Acme A1 0.4 nozzle","process":"Complete Process","filaments":["Acme PLA"]}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::Center,
    };
    let settings = profile_settings(
        b"solid square\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0.2\nvertex 0 1 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 -1 0.2\nvertex 1 0 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex -1 0 0.2\nvertex 0 -1 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 1 0.2\nvertex -1 0 0.2\nendloop\nendfacet\nendsolid square",
        GuiProfileSliceRequest(request),
    )
    .await
    .unwrap();
    let value = serde_json::to_value(settings).unwrap();
    assert_eq!(value["layer_height"], json!("0.25"));
}
