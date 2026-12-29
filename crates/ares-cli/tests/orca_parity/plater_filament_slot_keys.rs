//! Nullable per-filament keys after adding, deleting or repointing a slot
//! (`docs/architecture/web-nullable-filament-keys.md`). Expected values are the original
//! 2.5.0 window saves from gui-probe runs w24-687-save (add), w24-687-delete2 (delete) and
//! w24-687-b4save (change preset); the session route is the browser import/profile-save path.

use std::path::Path;

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GenerationMetadata, GuiProfileSliceRequest, LoadStrategy,
    Placement, PlaterSession, ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::{Value, json};

use crate::runner::repo_root;

const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const BASELINE4: &str = "tests/parity/painted-beam/baseline4.3mf";
const CREALITY_SELECTION: &str = r#"{"from_project":true,"load_and_select":"always"}"#;
const CREALITY_PETG: &str = r#"{"machine":"Creality Ender-3 0.4 nozzle","process":"0.20mm Standard @Creality Ender3 0.4","filaments":["Generic PLA @Creality","Generic PETG @Creality"]}"#;

include!("plater_filament_slot_keys_expected.rs");

fn vendor(root: &Path, name: &str) -> Value {
    let index: Value =
        serde_json::from_slice(&std::fs::read(root.join(format!("{name}.json"))).unwrap()).unwrap();
    let files = [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ]
    .into_iter()
    .flat_map(|kind| index[kind].as_array().into_iter().flatten())
    .map(|entry| {
        let path = entry["sub_path"].as_str().unwrap();
        let value: Value =
            serde_json::from_slice(&std::fs::read(root.join(name).join(path)).unwrap()).unwrap();
        (path.to_owned(), value)
    })
    .collect::<serde_json::Map<_, _>>();
    json!({"id": name, "index": index, "files": files})
}

fn catalog(vendors: &[&str]) -> String {
    let root = repo_root().join("OrcaSlicer/resources/profiles");
    let vendors: Vec<Value> = vendors.iter().map(|name| vendor(&root, name)).collect();
    json!({"vendors": vendors, "imports": []}).to_string()
}

fn open_session(path: &str, catalog: &str, selection: &str) -> PlaterSession {
    let input = std::fs::read(repo_root().join(path)).unwrap();
    let filename = Path::new(path).file_name().unwrap().to_str().unwrap();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename,
        catalog_json: catalog,
        selection_json: selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(ares_core::import_three_mf(
            input,
            LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG,
            request,
        ))
        .unwrap();
    PlaterSession::from_import_with_presets(imported, filename, catalog).unwrap()
}

fn save(session: &PlaterSession, filename: &str, catalog: &str, selection: &str) -> Value {
    let overrides = ConfigOverrides::default();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename,
        catalog_json: catalog,
        selection_json: selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    let bytes = session.save_project_with_profiles(request).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("Metadata/project_settings.config").unwrap(),
        &mut text,
    )
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn assert_nullable(settings: &Value, expected: &[(&str, &[&str])]) {
    for (key, values) in expected {
        assert_eq!(
            settings.get(*key).and_then(Value::as_array),
            Some(&values.iter().map(|value| json!(value)).collect::<Vec<_>>()),
            "nullable filament key {key}"
        );
    }
}

#[test]
fn added_filament_slot_matches_original_nullable_defaults() {
    let catalog = catalog(&["OrcaFilamentLibrary", "Creality"]);
    let mut session = open_session(PAINTED, &catalog, CREALITY_SELECTION);
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    let saved = save(
        &session,
        "painted-split-beam-on.3mf",
        &catalog,
        CREALITY_SELECTION,
    );
    assert_nullable(&saved, ADDED);
}

#[test]
fn deleted_filament_slot_matches_original_nullable_defaults() {
    let catalog = catalog(&["OrcaFilamentLibrary", "Creality"]);
    let mut session = open_session(PAINTED, &catalog, CREALITY_SELECTION);
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 2 })
        .unwrap();
    let saved = save(
        &session,
        "painted-split-beam-on.3mf",
        &catalog,
        CREALITY_SELECTION,
    );
    assert_nullable(&saved, DELETED);
}

#[test]
fn changed_filament_preset_matches_original_nullable_defaults() {
    let catalog = catalog(&["OrcaFilamentLibrary", "BBL"]);
    let original = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.16mm Optimal @BBL X1C",
        "filaments": [
            "Bambu PLA Basic @BBL X1C",
            "Bambu PLA Matte @BBL X1C",
            "Bambu PLA Matte @BBL X1C",
            "Bambu PLA Matte @BBL X1C"
        ]
    })
    .to_string();
    let changed = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.16mm Optimal @BBL X1C",
        "filaments": [
            "Generic PLA",
            "Bambu PLA Matte @BBL X1C",
            "Bambu PLA Matte @BBL X1C",
            "Bambu PLA Matte @BBL X1C"
        ]
    })
    .to_string();
    let session = open_session(BASELINE4, &catalog, &original);
    let saved = save(&session, "baseline4.3mf", &catalog, &changed);
    assert_nullable(&saved, CHANGED);
}

fn slice_gcode(session: &PlaterSession, filename: &str, catalog: &str, selection: &str) -> String {
    let overrides = ConfigOverrides::default();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename,
        catalog_json: catalog,
        selection_json: selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    let gcode = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(slice_plater_with_profiles(
            session,
            request,
            false,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        ))
        .unwrap()
        .gcode;
    String::from_utf8(gcode).unwrap()
}

#[test]
fn changed_painted_slot_to_absent_creality_preset_matches_window() {
    // Window witness w24-687-wit14 (2.5.0, Creality system presets installed): opening
    // painted-split-beam-on.3mf and picking Generic PETG @Creality for slot 2 saved
    // filament_retract_length_nc = ["nil", "nil"] (filament_flow_ratio ["0.98", "0.95"]).
    // The G-code header omits the all-nil option (GCode.cpp:8305-8370).
    let catalog = catalog(&["OrcaFilamentLibrary", "Creality"]);
    let session = open_session(PAINTED, &catalog, CREALITY_SELECTION);
    let saved = save(
        &session,
        "painted-split-beam-on.3mf",
        &catalog,
        CREALITY_PETG,
    );
    assert_eq!(
        saved.get("filament_retract_length_nc"),
        Some(&json!(["nil", "nil"]))
    );
    assert_eq!(
        saved.get("filament_flow_ratio"),
        Some(&json!(["0.98", "0.95"]))
    );
    let gcode = slice_gcode(
        &session,
        "painted-split-beam-on.3mf",
        &catalog,
        CREALITY_PETG,
    );
    assert!(
        !gcode
            .lines()
            .any(|line| line.starts_with("; filament_retract_length_nc = ")),
        "all-nil filament_retract_length_nc must not be emitted"
    );
    assert!(
        gcode
            .lines()
            .any(|line| line == "; filament_flow_ratio = 0.98,0.95")
    );
}
