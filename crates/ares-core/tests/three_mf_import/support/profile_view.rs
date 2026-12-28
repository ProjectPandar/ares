use ares_core::{ConfigOverrides, LoadStrategy, PlaterSession, ProfileSliceRequest};

pub async fn check() {
    let catalog = super::catalog();
    let input = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/three-mf-geometry-import/other-absent.3mf"),
    )
    .unwrap();
    let overrides = ConfigOverrides::default();
    let imported = ares_core::import_three_mf(
        &input,
        LoadStrategy::LOAD_MODEL,
        ProfileSliceRequest {
            filename: "other-absent.3mf",
            catalog_json: &catalog,
            selection_json: super::SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::Center,
        },
    )
    .await
    .unwrap();
    let session = PlaterSession::from_import(imported).unwrap();
    let dirty = ConfigOverrides::from_json(br#"{"layer_height":"0.19"}"#).unwrap();
    let request = || ProfileSliceRequest {
        filename: "other-absent.3mf",
        catalog_json: &catalog,
        selection_json: super::SELECTION,
        plate: None,
        overrides: &dirty,
        placement: ares_core::Placement::None,
    };
    let first = serde_json::to_value(session.profile_settings(request()).await.unwrap()).unwrap();
    let repeat = serde_json::to_value(session.profile_settings(request()).await.unwrap()).unwrap();
    assert_eq!(first, repeat);
    assert_eq!(
        first["layer_height"]
            .to_string()
            .trim_matches('"')
            .parse::<f64>()
            .unwrap(),
        0.19
    );
    assert_eq!(first["printer_settings_id"], "current-machine");
    assert_eq!(first["print_settings_id"], "current-process");
    assert_eq!(
        session.project().settings().process.object.layer_height.0,
        0.27
    );
    assert_eq!(session.project().objects().len(), 1);
    let artifacts = super::artifact_root().join("held-profile-settings");
    std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::write(
        artifacts.join("settings.json"),
        serde_json::to_vec_pretty(&first).unwrap(),
    )
    .unwrap();
}
