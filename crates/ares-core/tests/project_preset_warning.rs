//! `PresetBundle::validate_presets` (`PresetBundle.cpp:3356-3420`) over an archive's
//! embedded settings and the installed catalog, during the project import.

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlaterSession, ProfileSliceRequest,
    ProjectPresetWarning, ProjectPresetWarningKind,
};
use serde_json::{Value, json};

const ROOT_RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/root.model" Id="r1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#;

fn model_xml(published: bool) -> String {
    let published = if published {
        r#"<metadata name="orca_published">1</metadata>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <metadata name="OrcaSlicer">2.5.5</metadata>{published}
 <resources/><build/>
</model>"#
    )
}

fn project_3mf(settings: &Value, published: bool) -> Vec<u8> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write as _;
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options = zip::write::SimpleFileOptions::default();
        let model = model_xml(published);
        let settings = serde_json::to_string(settings).unwrap();
        for (path, bytes) in [
            ("_rels/.rels", ROOT_RELATIONSHIPS.as_bytes()),
            ("3D/root.model", model.as_bytes()),
            ("Metadata/project_settings.config", settings.as_bytes()),
        ] {
            writer.start_file(path, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    buffer.into_inner()
}

fn installed_catalog() -> String {
    let files = json!({
        "model.json": {"name": "Installed Model", "nozzle_diameter": "0.4"},
        "machine.json": {
            "type": "machine", "name": "Installed Printer", "from": "system",
            "instantiation": "true", "printer_model": "Installed Model",
            "printer_variant": "0.4", "nozzle_diameter": [0.4]
        },
        "process.json": {
            "type": "process", "name": "Installed Process", "from": "system",
            "instantiation": "true", "layer_height": "0.2"
        },
        "filament.json": {
            "type": "filament", "name": "Installed PLA", "from": "system",
            "instantiation": "true", "filament_diameter": ["1.75"]
        }
    });
    let vendor = json!({
        "id": "InstalledVendor",
        "index": {
            "name": "InstalledVendor",
            "machine_model_list": [{"name": "Installed Model", "sub_path": "model.json"}],
            "machine_list": [{"name": "Installed Printer", "sub_path": "machine.json"}],
            "process_list": [{"name": "Installed Process", "sub_path": "process.json"}],
            "filament_list": [{"name": "Installed PLA", "sub_path": "filament.json"}]
        },
        "files": files
    });
    json!({"vendors": [vendor], "imports": []}).to_string()
}

/// An opened project has one colour per filament.
fn with_colours(mut settings: Value) -> Value {
    let filaments = settings["filament_settings_id"].as_array().unwrap().len();
    settings["filament_colour"] = json!(vec!["#26A69A"; filaments]);
    settings
}

fn project(settings: Value) -> Vec<u8> {
    project_3mf(&with_colours(settings), false)
}

async fn warning(bytes: &[u8]) -> Option<ProjectPresetWarning> {
    let installed = installed_catalog();
    warning_with(bytes, &installed, &installed).await
}

/// `current` has the presets of the project that is open when `bytes` is opened.
async fn warning_with(
    bytes: &[u8],
    current: &str,
    installed: &str,
) -> Option<ProjectPresetWarning> {
    let overrides = ConfigOverrides::default();
    let imported = ares_core::import_three_mf(
        bytes,
        LoadStrategy::LOAD_CONFIG,
        ProfileSliceRequest {
            filename: "project.3mf",
            catalog_json: current,
            selection_json: r#"{"from_project":true}"#,
            plate: None,
            overrides: &overrides,
            placement: Placement::None,
        },
    )
    .await
    .unwrap();
    let session =
        PlaterSession::from_import_with_presets(imported, "project.3mf", installed).unwrap();
    session.import_info().unwrap().preset_warning.clone()
}

#[tokio::test]
async fn customized_presets_are_the_sorted_untrusted_printer_and_filament_names() {
    let bytes = project(json!({
        "printer_settings_id": "Missing Printer",
        "filament_settings_id": ["Missing PLA", "Installed PLA", "Missing ABS"],
        "filament_diameter": ["1.75", "1.75", "1.75"],
        "inherits_group": ["", "", "", "", ""]
    }));
    assert_eq!(
        warning(&bytes).await,
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::CustomizedPresets,
            names: vec![
                "Missing ABS".to_owned(),
                "Missing PLA".to_owned(),
                "Missing Printer".to_owned()
            ]
        })
    );
}

#[tokio::test]
async fn the_presets_of_the_project_open_before_do_not_decide() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Installed PLA"],
        "filament_diameter": ["1.75"]
    }));
    let current = json!({"vendors": [], "imports": []}).to_string();
    assert_eq!(
        warning_with(&bytes, &current, &installed_catalog()).await,
        None
    );
}

#[tokio::test]
async fn a_project_preset_inheriting_an_installed_preset_is_trusted() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Project Custom PLA"],
        "filament_diameter": ["1.75"],
        "inherits_group": ["", "Installed PLA", ""]
    }));
    assert_eq!(warning(&bytes).await, None);
}

#[tokio::test]
async fn modified_gcode_keys_come_from_the_middle_filament_columns() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Installed PLA", "Installed PLA"],
        "filament_diameter": ["1.75", "1.75"],
        "different_settings_to_system": [
            "",
            "layer_height;machine_start_gcode;filament_start_gcode",
            "",
            ""
        ]
    }));
    assert_eq!(
        warning(&bytes).await,
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::ModifiedGcode,
            names: vec![
                "filament_start_gcode".to_owned(),
                "machine_start_gcode".to_owned()
            ]
        })
    );
}

#[tokio::test]
async fn undecodable_different_settings_keeps_keys_before_the_error() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Installed PLA", "Installed PLA"],
        "filament_diameter": ["1.75", "1.75"],
        "different_settings_to_system": [
            "",
            "filament_start_gcode;\"broken",
            "",
            ""
        ]
    }));
    assert_eq!(
        warning(&bytes).await,
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::ModifiedGcode,
            names: vec!["filament_start_gcode".to_owned()]
        })
    );
}

#[tokio::test]
async fn printer_and_last_filament_columns_are_outside_the_upstream_gcode_loop() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Installed PLA", "Installed PLA"],
        "filament_diameter": ["1.75", "1.75"],
        "different_settings_to_system": [
            "machine_start_gcode",
            "",
            "filament_end_gcode",
            "machine_end_gcode"
        ]
    }));
    assert_eq!(warning(&bytes).await, None);
}

#[tokio::test]
async fn a_missing_filament_diameter_counts_as_one_filament() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Missing PLA"]
    }));
    assert_eq!(
        warning(&bytes).await,
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::CustomizedPresets,
            names: vec!["Missing PLA".to_owned()]
        })
    );
}

#[tokio::test]
async fn published_projects_do_not_ask() {
    let settings = with_colours(json!({
        "printer_settings_id": "Missing Printer",
        "filament_settings_id": ["Missing PLA"],
        "filament_diameter": ["1.75"]
    }));
    assert_eq!(warning(&project_3mf(&settings, true)).await, None);
}

#[tokio::test]
async fn a_real_orca_project_with_no_installed_presets_warns() {
    let bytes = include_bytes!("../../../tests/parity/adaptive-octree-spacing/baseline.3mf");
    let result = warning(bytes).await;
    assert_eq!(
        result,
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::CustomizedPresets,
            names: vec![
                "Bambu Lab X1 Carbon 0.4 nozzle".to_owned(),
                "Bambu PLA Basic @BBL X1C".to_owned()
            ]
        })
    );
}
