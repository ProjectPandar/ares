//! Opens the published writer fixture through the normal session path.

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlaterSession, ProfileSliceRequest, import_three_mf,
};
use serde_json::json;

pub(super) fn open_published_cube(catalog_json: &str) -> PlaterSession {
    let selection = json!({
        "machine": "Creality Ender-3 0.4 nozzle",
        "process": "0.20mm Standard @Creality Ender3 0.4",
        "filaments": ["Generic PLA @Creality"]
    })
    .to_string();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let imported = runtime
        .block_on(import_three_mf(
            &std::fs::read(super::published_writer::fixture_path()).unwrap(),
            LoadStrategy::CHECK_VERSION
                | LoadStrategy::LOAD_MODEL
                | LoadStrategy::LOAD_CONFIG
                | LoadStrategy::LOAD_AUXILIARY,
            ProfileSliceRequest {
                filename: "published-cube.3mf",
                catalog_json,
                selection_json: &selection,
                plate: None,
                overrides: &ConfigOverrides::default(),
                placement: Placement::None,
            },
        ))
        .unwrap();
    PlaterSession::from_import_with_presets(
        imported,
        "published-cube.3mf",
        catalog_json,
        &["Generic PLA @Creality".to_owned()],
    )
    .unwrap()
}
