use ares_core::{
    ConfigOverrides, GenerationMetadata, LoadStrategy, PlaterSession, PlaterSlice,
    ProfileSliceRequest, SlicerContext,
};
use serde_json::json;

pub async fn blank_project_becomes_current() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/arachne/default-prisms.3mf");
    let input = std::fs::read(path).unwrap();
    let overrides = ConfigOverrides::default();
    let imported = ares_core::import_three_mf(
        &input,
        LoadStrategy::from_bits_retain(30),
        ProfileSliceRequest {
            filename: "default-prisms.3mf",
            catalog_json: r#"{"vendors":[],"imports":[]}"#,
            selection_json: r#"{"from_project":true}"#,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    let settings = imported.model.settings();
    assert_eq!(
        settings.project.preset.printer_settings_id.0,
        "Snapmaker A250 (0.4 nozzle)"
    );
    assert_eq!(
        settings.project.preset.print_settings_id.0,
        "0.16 Optimal @Snapmaker (0.4 nozzle)"
    );
    assert_eq!(
        settings.project.preset.filament_settings_id.0,
        ["Snapmaker PLA"]
    );
    assert_eq!(settings.process.object.layer_height.0, 0.16);
    let info = serde_json::to_value(&imported.info).unwrap();
    assert_eq!(info["effective_strategy"], "project");
    assert_eq!(info["config_loaded"]["layer_height"], "0.16");
    let mut session = PlaterSession::from_import(imported).unwrap();
    let output = ares_core::slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let legacy = ares_core::slice_project_plate_processed(
        &input,
        GenerationMetadata::default(),
        None,
        &overrides,
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let artifacts = super::artifact_root().join("blank-project");
    std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::write(
        artifacts.join("import.json"),
        serde_json::to_vec_pretty(&info).unwrap(),
    )
    .unwrap();
    std::fs::write(artifacts.join("imported.gcode"), &output.gcode).unwrap();
    std::fs::write(artifacts.join("legacy-project.gcode"), &legacy.gcode).unwrap();
    // The command line leaves the AMS counts empty, the window has its sidebar's two empty tables (Plater.cpp:1526-1539).
    let legacy = String::from_utf8(legacy.gcode).unwrap().replace(
        "; extruder_ams_count = \n",
        "; extruder_ams_count = 1#0|4#0;1#0|4#0\n",
    );
    assert_eq!(String::from_utf8(output.gcode).unwrap(), legacy);
}

pub async fn blank_geometry_requires_current() {
    let fixture_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/three-mf-geometry-import");
    let overrides = ConfigOverrides::default();
    let mut artifacts = Vec::new();
    for (name, mask) in [
        ("other-absent.3mf", 30),
        ("bambu-modern-absent.3mf", 30),
        ("bambu-modern-nonempty.3mf", 4),
        ("prusa-absent.3mf", 30),
    ] {
        let input = std::fs::read(fixture_root.join(name)).unwrap();
        let result = ares_core::import_three_mf(
            &input,
            LoadStrategy::from_bits_retain(mask),
            ProfileSliceRequest {
                filename: name,
                catalog_json: r#"{"vendors":[],"imports":[]}"#,
                selection_json: r#"{"from_project":true}"#,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            },
        )
        .await;
        let message = match result {
            Err(ares_core::SliceError::InvalidInput(message)) => message,
            Err(error) => panic!("unexpected request error: {error}"),
            Ok(_) => panic!("geometry imported without current presets: {mask}/{name}"),
        };
        assert_eq!(
            message,
            "3MF geometry import requires explicit current profile selection"
        );
        artifacts.push(json!({"scope":"request_validation", "fixture":name, "strategy_mask":mask, "error":message}));
    }
    let root = super::artifact_root();
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("blank-geometry-current-required.json"),
        serde_json::to_vec_pretty(&artifacts).unwrap(),
    )
    .unwrap();
}

pub async fn project_profiles_feed_geometry() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity");
    let input = std::fs::read(root.join("arachne/default-prisms.3mf")).unwrap();
    let overrides = ConfigOverrides::default();
    let project = ares_core::import_three_mf(
        &input,
        LoadStrategy::from_bits_retain(30),
        ProfileSliceRequest {
            filename: "default-prisms.3mf",
            catalog_json: r#"{"vendors":[],"imports":[]}"#,
            selection_json: r#"{"from_project":true}"#,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    let session = PlaterSession::from_import(project).unwrap();
    let dirty = ConfigOverrides::from_json(br#"{"layer_height":"0.19"}"#).unwrap();
    let bundle = session.current_profiles(&dirty).unwrap();
    let snapshot = serde_json::to_value(&bundle).unwrap();
    assert_eq!(snapshot["profiles"].as_array().unwrap().len(), 3);
    let machine = &snapshot["profiles"][0];
    let process = &snapshot["profiles"][1];
    let filament = &snapshot["profiles"][2];
    assert_eq!(machine["name"], "Snapmaker A250 (0.4 nozzle)");
    assert_eq!(process["name"], "0.16 Optimal @Snapmaker (0.4 nozzle)");
    assert_eq!(filament["name"], "Snapmaker PLA");
    assert!(machine.get("layer_height").is_none());
    assert!(filament.get("layer_height").is_none());
    assert_eq!(process["layer_height"], "0.19");
    let catalog = json!({"vendors":[], "imports":[snapshot]}).to_string();
    let selection = json!({"machine":"Snapmaker A250 (0.4 nozzle)","process":"0.16 Optimal @Snapmaker (0.4 nozzle)","filaments":["Snapmaker PLA"]}).to_string();
    let geometry = ares_core::import_three_mf(
        std::fs::read(root.join("three-mf-geometry-import/other-absent.3mf")).unwrap(),
        LoadStrategy::LOAD_MODEL,
        ProfileSliceRequest {
            filename: "other-absent.3mf",
            catalog_json: &catalog,
            selection_json: &selection,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::Center,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        geometry
            .model
            .settings()
            .project
            .preset
            .printer_settings_id
            .0,
        "Snapmaker A250 (0.4 nozzle)"
    );
    assert_eq!(
        geometry.model.settings().process.object.layer_height.0,
        0.19
    );
    let mut model = PlaterSession::from_import(geometry).unwrap();
    let output = ares_core::slice_plater_plate(
        &mut model,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    assert!(
        std::str::from_utf8(&output.gcode)
            .unwrap()
            .lines()
            .any(|line| line.starts_with("G1 ") && line.contains(" E"))
    );
    assert_eq!(
        session.project().settings().process.object.layer_height.0,
        0.16
    );
    let artifacts = super::artifact_root().join("project-current-geometry");
    std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::write(
        artifacts.join("current-profiles.json"),
        serde_json::to_vec_pretty(&bundle).unwrap(),
    )
    .unwrap();
    std::fs::write(artifacts.join("geometry.gcode"), output.gcode).unwrap();
}
