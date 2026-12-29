//! Nullable per-filament keys after adding, deleting or repointing a slot
//! (`docs/architecture/web-nullable-filament-keys.md`). Expected values are the original
//! 2.5.0 window saves from gui-probe runs w24-687-save (add), w24-687-delete2 (delete) and
//! w24-687-b4save (change preset); the session route is the browser import/profile-save path.

use std::path::Path;

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GuiProfileSliceRequest, LoadStrategy, Placement,
    PlaterSession, ProfileSliceRequest,
};
use serde_json::{Value, json};

use crate::runner::repo_root;

const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const BASELINE4: &str = "tests/parity/painted-beam/baseline4.3mf";
const CREALITY_SELECTION: &str = r#"{"from_project":true,"load_and_select":"always"}"#;

const ADDED: &[(&str, &[&str])] = &[
    ("filament_adaptive_volumetric_speed", &["0", "0", "0"]),
    ("filament_cooling_before_tower", &["10", "10", "10"]),
    ("filament_deretraction_speed", &["nil", "nil", "nil"]),
    ("filament_flow_ratio", &["0.98", "0.98", "0.98"]),
    ("filament_flush_temp", &["0", "0", "0"]),
    ("filament_flush_temp_fast", &["0", "0", "0"]),
    ("filament_flush_volumetric_speed", &["0", "0", "0"]),
    ("filament_ironing_flow", &["nil", "nil", "nil"]),
    ("filament_ironing_inset", &["nil", "nil", "nil"]),
    ("filament_ironing_spacing", &["nil", "nil", "nil"]),
    ("filament_ironing_speed", &["nil", "nil", "nil"]),
    ("filament_long_retractions_when_cut", &["nil", "nil", "nil"]),
    ("filament_pre_cooling_temperature", &["0", "0", "0"]),
    ("filament_pre_cooling_temperature_nc", &["0", "0", "0"]),
    ("filament_preheat_temperature_delta", &["0", "0", "0"]),
    ("filament_ramming_travel_time", &["0", "0", "0"]),
    ("filament_ramming_travel_time_nc", &["0", "0", "0"]),
    ("filament_ramming_volumetric_speed", &["-1", "-1", "-1"]),
    ("filament_ramming_volumetric_speed_nc", &["-1", "-1", "-1"]),
    ("filament_retract_after_wipe", &["nil", "nil", "nil"]),
    ("filament_retract_before_wipe", &["nil", "nil", "nil"]),
    ("filament_retract_length_nc", &["10", "10", "10"]),
    ("filament_retract_length_toolchange", &["nil", "nil", "nil"]),
    ("filament_retract_lift_above", &["nil", "nil", "nil"]),
    ("filament_retract_lift_below", &["nil", "nil", "nil"]),
    ("filament_retract_lift_enforce", &["nil", "nil", "nil"]),
    ("filament_retract_restart_extra", &["nil", "nil", "nil"]),
    (
        "filament_retract_restart_extra_toolchange",
        &["nil", "nil", "nil"],
    ),
    (
        "filament_retract_when_changing_layer",
        &["nil", "nil", "nil"],
    ),
    (
        "filament_retraction_distances_when_cut",
        &["nil", "nil", "nil"],
    ),
    ("filament_retraction_length", &["nil", "nil", "nil"]),
    ("filament_retraction_minimum_travel", &["nil", "nil", "nil"]),
    ("filament_retraction_speed", &["nil", "nil", "nil"]),
    ("filament_wipe", &["nil", "nil", "nil"]),
    ("filament_wipe_distance", &["nil", "nil", "nil"]),
    ("filament_z_hop", &["nil", "nil", "nil"]),
    ("filament_z_hop_types", &["nil", "nil", "nil"]),
    ("long_retractions_when_ec", &["0", "0", "0"]),
    ("retraction_distances_when_ec", &["10", "10", "10"]),
];

const DELETED: &[(&str, &[&str])] = &[
    ("filament_adaptive_volumetric_speed", &["0"]),
    ("filament_cooling_before_tower", &["10"]),
    ("filament_deretraction_speed", &["nil"]),
    ("filament_flow_ratio", &["0.98"]),
    ("filament_flush_temp", &["0"]),
    ("filament_flush_temp_fast", &["0"]),
    ("filament_flush_volumetric_speed", &["0"]),
    ("filament_ironing_flow", &["nil"]),
    ("filament_ironing_inset", &["nil"]),
    ("filament_ironing_spacing", &["nil"]),
    ("filament_ironing_speed", &["nil"]),
    ("filament_long_retractions_when_cut", &["nil"]),
    ("filament_pre_cooling_temperature", &["0"]),
    ("filament_pre_cooling_temperature_nc", &["0"]),
    ("filament_preheat_temperature_delta", &["0"]),
    ("filament_ramming_travel_time", &["0"]),
    ("filament_ramming_travel_time_nc", &["0"]),
    ("filament_ramming_volumetric_speed", &["-1"]),
    ("filament_ramming_volumetric_speed_nc", &["-1"]),
    ("filament_retract_after_wipe", &["nil"]),
    ("filament_retract_before_wipe", &["nil"]),
    ("filament_retract_length_nc", &["10"]),
    ("filament_retract_length_toolchange", &["nil"]),
    ("filament_retract_lift_above", &["nil"]),
    ("filament_retract_lift_below", &["nil"]),
    ("filament_retract_lift_enforce", &["nil"]),
    ("filament_retract_restart_extra", &["nil"]),
    ("filament_retract_restart_extra_toolchange", &["nil"]),
    ("filament_retract_when_changing_layer", &["nil"]),
    ("filament_retraction_distances_when_cut", &["nil"]),
    ("filament_retraction_length", &["nil"]),
    ("filament_retraction_minimum_travel", &["nil"]),
    ("filament_retraction_speed", &["nil"]),
    ("filament_wipe", &["nil"]),
    ("filament_wipe_distance", &["nil"]),
    ("filament_z_hop", &["nil"]),
    ("filament_z_hop_types", &["nil"]),
    ("long_retractions_when_ec", &["0"]),
    ("retraction_distances_when_ec", &["10"]),
];

const CHANGED: &[(&str, &[&str])] = &[
    (
        "filament_adaptive_volumetric_speed",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_cooling_before_tower",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_deretraction_speed",
        &["nil", "nil", "40", "nil", "40", "nil", "40"],
    ),
    (
        "filament_flow_ratio",
        &["0.98", "0.98", "0.985", "0.98", "0.985", "0.98", "0.985"],
    ),
    ("filament_flush_temp", &["0", "0", "0", "0", "0", "0", "0"]),
    ("filament_flush_temp_fast", &["0", "0", "0", "0"]),
    (
        "filament_flush_volumetric_speed",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_ironing_flow",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_ironing_inset",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_ironing_spacing",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_ironing_speed",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_long_retractions_when_cut",
        &["nil", "1", "1", "1", "1", "1", "1"],
    ),
    (
        "filament_pre_cooling_temperature",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_pre_cooling_temperature_nc",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_preheat_temperature_delta",
        &["0", "10", "10", "10", "10", "10", "10"],
    ),
    (
        "filament_ramming_travel_time",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_ramming_travel_time_nc",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "filament_ramming_volumetric_speed",
        &["-1", "-1", "-1", "-1", "-1", "-1", "-1"],
    ),
    (
        "filament_ramming_volumetric_speed_nc",
        &["-1", "-1", "-1", "-1", "-1", "-1", "-1"],
    ),
    (
        "filament_retract_after_wipe",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_before_wipe",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_length_nc",
        &["14", "14", "14", "14", "14", "14", "14"],
    ),
    (
        "filament_retract_length_toolchange",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_lift_above",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_lift_below",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_lift_enforce",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_restart_extra",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_restart_extra_toolchange",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retract_when_changing_layer",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retraction_distances_when_cut",
        &["nil", "18", "18", "18", "18", "18", "18"],
    ),
    (
        "filament_retraction_length",
        &["nil", "nil", "0.4", "nil", "0.4", "nil", "0.4"],
    ),
    (
        "filament_retraction_minimum_travel",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_retraction_speed",
        &["nil", "nil", "40", "nil", "40", "nil", "40"],
    ),
    (
        "filament_wipe",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_wipe_distance",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "filament_z_hop",
        &["nil", "nil", "0.6", "nil", "0.6", "nil", "0.6"],
    ),
    (
        "filament_z_hop_types",
        &["nil", "nil", "nil", "nil", "nil", "nil", "nil"],
    ),
    (
        "long_retractions_when_ec",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
    (
        "retraction_distances_when_ec",
        &["0", "0", "0", "0", "0", "0", "0"],
    ),
];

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
