//! A preset saved inside the project is written into the 3MF as `Preset::save` writes it
//! (`PresetCollection::get_preset_differed_for_save`, `Preset.cpp:2178-2245`): its changes and
//! its parent. The original drops an embedded preset whose parent it cannot find
//! (`load_project_embedded_presets`, `Preset.cpp:2374-2404`).

use ares_core::{
    ConfigOverrides, GuiProfileSliceRequest, Placement, PlaterSession, PresetRef,
    PresetSaveOptions, ProfileSliceRequest, preset_save_as_with_options,
};
use serde_json::{Value, json};

const CUBE: &[u8] = include_bytes!("../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");

fn catalog(imports: &Value) -> String {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Acme One", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "model.json": {"name": "Acme One", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": "Acme One 0.4 nozzle", "from": "system",
                "instantiation": "true", "printer_model": "Acme One", "printer_variant": "0.4",
                "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "Acme Fine", "from": "system", "instantiation": "true"
            },
            "pla.json": {
                "type": "filament", "name": "Acme PLA", "from": "system", "instantiation": "true",
                "filament_density": ["1.24"], "nozzle_temperature": ["205"]
            }
        }
    }], "imports": imports})
    .to_string()
}

#[tokio::test]
async fn a_preset_saved_in_the_project_is_written_with_its_parent_and_changes() {
    let saved = preset_save_as_with_options(
        &catalog(&json!([])),
        PresetRef {
            kind: "filament",
            name: "Acme PLA",
        },
        "Project PLA",
        &ConfigOverrides::from_json(br#"{"filament_density":["1.39"]}"#).unwrap(),
        &PresetSaveOptions {
            save_to_project: true,
            ..Default::default()
        },
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved["inherits"], "Acme PLA");
    assert_eq!(saved["filament_density"], json!(["1.39"]));

    let mut import = saved.clone();
    import["type"] = json!("filament");
    let catalog = catalog(&json!([{"profiles": [import]}]));
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "project.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"machine":"Acme One 0.4 nozzle","process":"Acme Fine","filaments":["Project PLA","Acme PLA"]}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = ares_core::import_three_mf(
        CUBE.to_vec(),
        ares_core::LoadStrategy::LOAD_MODEL
            | ares_core::LoadStrategy::LOAD_CONFIG
            | ares_core::LoadStrategy::LOAD_AUXILIARY,
        request,
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "project.3mf", &catalog, &[]).unwrap();
    let request = GuiProfileSliceRequest(request);
    let project = session.save_project_with_profiles(request).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    let mut member =
        |name: &str| -> Value { serde_json::from_reader(archive.by_name(name).unwrap()).unwrap() };
    assert_eq!(member("Metadata/filament_settings_1.config"), saved);
    let settings = member("Metadata/project_settings.config");
    assert_eq!(
        settings["filament_settings_id"],
        json!(["Project PLA", "Acme PLA"])
    );
    assert_eq!(settings["filament_density"], json!(["1.39", "1.24"]));
}
