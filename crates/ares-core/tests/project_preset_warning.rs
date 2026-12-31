//! `PresetBundle::validate_presets` (`PresetBundle.cpp:3356-3420`) over an archive's
//! embedded settings and the installed catalog, before any project selection.

use ares_core::{PresetCatalogHandle, ProjectPresetWarning, ProjectPresetWarningKind};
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

fn installed_catalog() -> PresetCatalogHandle {
    let mut catalog = PresetCatalogHandle::new();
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
    catalog.add_vendor(vendor.to_string().as_bytes()).unwrap();
    catalog
}

fn project(settings: Value) -> Vec<u8> {
    project_3mf(&settings, false)
}

fn warning(bytes: &[u8]) -> Option<ProjectPresetWarning> {
    installed_catalog().project_preset_warning(bytes).unwrap()
}

#[test]
fn customized_presets_are_the_sorted_untrusted_printer_and_filament_names() {
    let bytes = project(json!({
        "printer_settings_id": "Missing Printer",
        "filament_settings_id": ["Missing PLA", "Installed PLA", "Missing ABS"],
        "filament_diameter": ["1.75", "1.75", "1.75"],
        "inherits_group": ["", "", "", "", ""]
    }));
    assert_eq!(
        warning(&bytes),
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

#[test]
fn a_project_preset_inheriting_an_installed_preset_is_trusted() {
    let bytes = project(json!({
        "printer_settings_id": "Installed Printer",
        "filament_settings_id": ["Project Custom PLA"],
        "filament_diameter": ["1.75"],
        "inherits_group": ["", "Installed PLA", ""]
    }));
    assert_eq!(warning(&bytes), None);
}

#[test]
fn modified_gcode_keys_come_from_the_middle_filament_columns() {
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
        warning(&bytes),
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::ModifiedGcode,
            names: vec![
                "filament_start_gcode".to_owned(),
                "machine_start_gcode".to_owned()
            ]
        })
    );
}

#[test]
fn undecodable_different_settings_keeps_keys_before_the_error() {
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
        warning(&bytes),
        Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::ModifiedGcode,
            names: vec!["filament_start_gcode".to_owned()]
        })
    );
}

#[test]
fn printer_and_last_filament_columns_are_outside_the_upstream_gcode_loop() {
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
    assert_eq!(warning(&bytes), None);
}

#[test]
fn published_projects_and_archives_without_project_config_do_not_ask() {
    let settings = json!({
        "printer_settings_id": "Missing Printer",
        "filament_settings_id": ["Missing PLA"],
        "filament_diameter": ["1.75"]
    });
    assert_eq!(
        warning(&project_3mf(&settings, true)),
        None,
        "published 3MF skips the warning"
    );
    assert_eq!(
        installed_catalog()
            .project_preset_warning(&project_3mf(&json!({}), false))
            .unwrap(),
        None,
        "empty project config skips the warning"
    );
}

#[test]
fn a_real_orca_project_with_no_installed_presets_warns() {
    let bytes = include_bytes!("../../../tests/parity/adaptive-octree-spacing/baseline.3mf");
    let catalog = PresetCatalogHandle::new();
    let result = catalog.project_preset_warning(bytes).unwrap();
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
