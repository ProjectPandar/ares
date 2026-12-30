#[path = "support/session.rs"]
mod session;
pub use session::imported_model_slices_without_project_reload;
#[path = "support/blank.rs"]
pub mod blank;
#[path = "support/profile_view.rs"]
pub mod profile_view;
pub use blank::{blank_geometry_requires_current, blank_project_becomes_current};

use std::path::PathBuf;

use ares_core::{ConfigOverrides, LoadStrategy, ProfileSliceRequest};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [{
        "id": "SyntheticCurrent",
        "index": {"name": "SyntheticCurrent",
            "machine_model_list": [{"name": "SyntheticCube", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}], "filament_list": [{"sub_path": "filament.json"}]},
        "files": {
            "model.json": {"name": "SyntheticCube", "nozzle_diameter": "0.4"},
            "machine.json": {"type": "machine", "name": "current-machine", "from": "system",
                "instantiation": "true", "printer_model": "SyntheticCube", "printer_variant": "0.4",
                "nozzle_diameter": [0.4], "layer_change_gcode": "G92 E0", "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
            "process.json": {"type": "process", "name": "current-process", "from": "system",
                "instantiation": "true", "layer_height": "0.27"},
            "filament.json": {"type": "filament", "name": "current-filament", "from": "system",
                "instantiation": "true", "filament_diameter": [1.75]}
        }
    }], "imports": []}).to_string()
}

const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;

fn artifact_root() -> PathBuf {
    std::env::var_os("ARES_3MF_IMPORT_ARTIFACTS").map_or_else(
        || std::env::temp_dir().join(format!("ares-three-mf-import-{}", std::process::id())),
        PathBuf::from,
    )
}

pub async fn deferred_flags_reported() {
    let filename = "bambu-modern-nonempty.3mf";
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/three-mf-geometry-import")
        .join(filename);
    let raw = 4 | 16 | 32 | 64 | 0x10000 | 0x80;
    let strategy = LoadStrategy::from_bits_retain(raw);
    assert_eq!(strategy.bits(), raw);
    assert!(strategy.contains(LoadStrategy::LOAD_MODEL | LoadStrategy::SILENCE));
    assert!(!strategy.contains(LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG));
    assert_eq!(LoadStrategy::RESTORE.bits(), 0x10000 | 4 | 8 | 16 | 32);
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let imported = ares_core::import_three_mf(
        std::fs::read(path).unwrap(),
        strategy,
        ProfileSliceRequest {
            filename,
            catalog_json: &catalog,
            selection_json: SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    let info = serde_json::to_value(&imported.info).unwrap();
    let root = artifact_root();
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("deferred-strategy-flags.json"),
        serde_json::to_vec_pretty(&info).unwrap(),
    )
    .unwrap();
    assert_eq!(info["strategy_mask"], raw);
    assert_eq!(info["deferred_strategy_mask"], raw & !0x0f);
    assert_eq!(info["effective_strategy"], "geometry");
    assert_eq!(
        imported.model.settings().process.object.layer_height.0,
        0.27
    );
}

pub async fn overrides_preserved() {
    let filename = "bambu-modern-nonempty.3mf";
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/three-mf-geometry-import")
        .join(filename);
    let catalog = catalog();
    let overrides = ConfigOverrides::from_json(br#"{"layer_height":"0.31"}"#).unwrap();
    let imported = ares_core::import_three_mf(
        std::fs::read(path).unwrap(),
        LoadStrategy::LOAD_MODEL,
        ProfileSliceRequest {
            filename,
            catalog_json: &catalog,
            selection_json: SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    let settings = imported.model.settings();
    let artifact = json!({"info": imported.info,
        "layer_height": settings.process.object.layer_height.0,
        "printer": settings.project.preset.printer_settings_id.0,
        "process": settings.project.preset.print_settings_id.0,
        "filaments": settings.project.preset.filament_settings_id.0});
    let root = artifact_root();
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("geometry-current-overrides.json"),
        serde_json::to_vec_pretty(&artifact).unwrap(),
    )
    .unwrap();
    assert_eq!(settings.process.object.layer_height.0, 0.31);
    assert_eq!(
        settings.project.preset.printer_settings_id.0,
        "current-machine"
    );
    assert_eq!(
        settings.project.preset.print_settings_id.0,
        "current-process"
    );
    assert_eq!(
        settings.project.preset.filament_settings_id.0,
        ["current-filament"]
    );
}

pub async fn opened_project_keeps_its_settings() {
    let filename = "clone-single.3mf";
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/planar-cut")
        .join(filename);
    let catalog = catalog();
    let previous_edits = ConfigOverrides::from_json(br#"{"layer_height":"0.31"}"#).unwrap();
    let imported = ares_core::import_three_mf(
        std::fs::read(path).unwrap(),
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG,
        ProfileSliceRequest {
            filename,
            catalog_json: &catalog,
            selection_json: SELECTION,
            plate: None,
            overrides: &previous_edits,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        serde_json::to_value(&imported.info).unwrap()["effective_strategy"],
        "project"
    );
    assert_eq!(imported.model.settings().process.object.layer_height.0, 0.2);
}
