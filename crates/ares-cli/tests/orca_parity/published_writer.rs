//! S4a: MinimalPublished writer and opened-published core state against the
//! source probe (`bbs_3mf.cpp:6341,6772-6798,7273-7325,9621-9734`,
//! `Plater.cpp:9152-9260,9519-9530,9656-9690,19816-19986`).

use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use ares_core::{
    ConfigOverrides, LoadStrategy, PlaterSession, ProfileSliceRequest, PublishedMaterialEntry,
    import_three_mf, is_published_3mf_archive,
};
use serde_json::{Value, json};

use super::published_load::probe;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/published-load/published-cube.3mf")
}

fn full_config() -> Value {
    json!({
        "layer_height": "0.28",
        "wall_loops": ["4"],
        "retraction_length": ["0.8"],
        "filament_colour": ["#FF0000"],
        "filament_type": ["PLA"],
        "filament_vendor": ["Generic"],
        "filament_ids": ["GFL99"],
        "filament_diameter": ["1.75"],
        "filament_self_index": ["1"],
        "filament_extruder_variant": ["Direct Drive Standard"],
        "filament_retraction_length": ["nil"],
        "wipe_tower_x": ["15"],
        "wipe_tower_y": ["220"],
        "wipe_tower_rotation_angle": "0",
        "printer_extruder_id": ["1"],
        "printer_extruder_variant": ["Direct Drive Standard"],
        "print_extruder_id": ["1"],
        "print_extruder_variant": ["Direct Drive Standard"],
        "extruder_type": ["Direct Drive"],
        "nozzle_volume_type": ["Standard"],
        "filament_map": ["1"],
        "filament_volume_map": ["0"]
    })
}

fn published_keys() -> Vec<String> {
    vec![
        "layer_height".to_owned(),
        "wall_loops".to_owned(),
        "retraction_length".to_owned(),
        "missing_key".to_owned(),
    ]
}

fn material_entries() -> Vec<PublishedMaterialEntry> {
    vec![PublishedMaterialEntry {
        filament_type: "PETG".to_owned(),
        filament_vendor: "Generic".to_owned(),
        filament_id: "GFG99".to_owned(),
        setting_id: String::new(),
        preset_name: "Generic PETG @Creality".to_owned(),
        slot: 0,
        keys: vec!["filament_retraction_length".to_owned()],
        full: false,
        full_keys: Vec::new(),
        publish_type: true,
        publish_type_value: "PETG".to_owned(),
        publish_color: true,
        color: "#123456".to_owned(),
        mixed_placeholder: false,
    }]
}

fn material_entries_json() -> Value {
    let entry = &material_entries()[0];
    json!([{
        "material": {
            "filament_type": entry.filament_type,
            "filament_vendor": entry.filament_vendor,
            "filament_id": entry.filament_id,
            "setting_id": entry.setting_id,
            "name": entry.preset_name,
        },
        "slot": entry.slot,
        "keys": entry.keys,
        "full": entry.full,
        "full_keys": entry.full_keys,
        "publish_type": entry.publish_type,
        "type": entry.publish_type_value,
        "publish_color": entry.publish_color,
        "color": entry.color,
    }])
}

fn write_native_published(directory: &Path, with_presets: bool) -> Option<PathBuf> {
    let output = directory.join("native.3mf");
    let request = json!({
        "mode": "writer",
        "model_3mf": fixture().display().to_string(),
        "output": output.display().to_string(),
        "data_dir": directory.join("data").display().to_string(),
        "full_config": full_config(),
        "published_keys": published_keys(),
        "material_keys": material_entries_json(),
        "metadata": {
            "Application": "BambuStudio-2.5.5",
            "OrcaSlicer": "2.5.5",
            "BambuStudio:3mfVersion": "1",
            "bamboo_slicer:Version3mf": "1"
        },
        "with_presets": with_presets,
        "with_plate": true,
        "loaded_identify_id": 8
    });
    let result = probe(&request)?;
    assert_eq!(result["ok"], true, "native writer failed");
    assert_eq!(
        result["published"], true,
        "native writer did not mark published"
    );
    assert_eq!(result["notices"], json!([]), "normalization notices");
    assert_eq!(result["warnings"], json!([]), "newline warning");
    Some(output)
}

fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            (file.name().to_owned(), {
                let mut data = Vec::new();
                std::io::Read::read_to_end(&mut file, &mut data).unwrap();
                data
            })
        })
        .collect()
}

fn metadata_items(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut reader = quick_xml::Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut result = BTreeMap::new();
    loop {
        match reader.read_event_into(&mut buf).unwrap() {
            quick_xml::events::Event::Start(element) if element.name().as_ref() == b"metadata" => {
                let mut name = String::new();
                for attribute in element.attributes() {
                    let attribute = attribute.unwrap();
                    if attribute.key.as_ref() == b"name" {
                        name = String::from_utf8(attribute.value.into_owned()).unwrap();
                    }
                }
                current = Some((name, String::new()));
            }
            quick_xml::events::Event::Text(text) => {
                if let Some((_, value)) = current.as_mut() {
                    value.push_str(
                        &quick_xml::escape::unescape(&String::from_utf8_lossy(text.as_ref()))
                            .unwrap(),
                    );
                }
            }
            quick_xml::events::Event::GeneralRef(reference) => {
                if let Some((_, value)) = current.as_mut() {
                    let name = reference.decode().unwrap();
                    if let Some(resolved) = quick_xml::escape::resolve_xml_entity(&name) {
                        value.push_str(resolved);
                    } else if let Some(number) = name.strip_prefix('#') {
                        let code = if let Some(hex) = number.strip_prefix('x') {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            number.parse().ok()
                        };
                        if let Some(character) = code.and_then(char::from_u32) {
                            value.push(character);
                        }
                    }
                }
            }
            quick_xml::events::Event::End(element) if element.name().as_ref() == b"metadata" => {
                if let Some((name, value)) = current.take() {
                    result.insert(name, value);
                }
            }
            quick_xml::events::Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    result
}

#[test]
fn published_minimal_writer_matches_source_members_and_metadata() {
    let Some(root) = crate::native_environment::value("ARES_PARITY_ARTIFACT_ROOT") else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("published-writer-")
        .tempdir_in(&root)
        .unwrap();
    let Some(native_path) = write_native_published(directory.path(), true) else {
        return;
    };
    let native_bytes = fs::read(&native_path).unwrap();
    assert!(is_published_3mf_archive(&native_bytes));

    let session =
        PlaterSession::load_named(fs::read(fixture()).unwrap(), "published-cube.3mf").unwrap();
    let overrides =
        ConfigOverrides::from_json(&serde_json::to_vec(&full_config()).unwrap()).unwrap();
    let export = session
        .export_published_3mf(&overrides, &published_keys(), &material_entries())
        .unwrap();
    assert_eq!(export.notices, Vec::<String>::new());
    assert_eq!(export.warnings, Vec::<String>::new());
    let ares_path = directory.path().join("ares.3mf");
    fs::write(&ares_path, &export.archive).unwrap();
    fs::write(
        Path::new(&root).join("published-writer-native.3mf"),
        &native_bytes,
    )
    .unwrap();
    fs::write(
        Path::new(&root).join("published-writer-ares.3mf"),
        &export.archive,
    )
    .unwrap();

    let native_members = members(&native_bytes);
    let ares_members = members(&export.archive);
    let native_names = native_members.keys().cloned().collect::<Vec<_>>();
    let ares_names = ares_members.keys().cloned().collect::<Vec<_>>();
    assert_eq!(ares_names, native_names, "archive member set");
    for omitted in [
        "Metadata/project_settings.config",
        "Metadata/process_settings_1.config",
        "Metadata/filament_settings_1.config",
        "Metadata/machine_settings_1.config",
    ] {
        assert!(
            !ares_members.contains_key(omitted),
            "unexpected member {omitted}"
        );
    }
    for name in &native_names {
        let native = &native_members[name];
        let ares = &ares_members[name];
        if native != ares {
            let native_text = String::from_utf8_lossy(native);
            let ares_text = String::from_utf8_lossy(ares);
            assert_eq!(ares_text, native_text, "archive member {name}");
            assert_eq!(ares, native, "archive member {name}");
        }
    }
    let native_meta = metadata_items(&native_members["3D/3dmodel.model"]);
    let ares_meta = metadata_items(&ares_members["3D/3dmodel.model"]);
    assert_eq!(ares_meta, native_meta, "root model metadata");
    for tag in [
        "Application",
        "OrcaSlicer",
        "BambuStudio:3mfVersion",
        "bamboo_slicer:Version3mf",
    ] {
        assert!(!ares_meta.contains_key(tag), "slicer tag {tag} survived");
    }
    let layout: Value =
        serde_json::from_str(ares_meta.get("orca_published_extruder_layout").unwrap()).unwrap();
    assert_eq!(
        layout,
        json!({
            "extruder_ids": [1],
            "variants": ["Direct Drive Standard"],
            "print_extruder_ids": [1],
            "print_variants": ["Direct Drive Standard"]
        })
    );

    let native_open = probe(&json!({
        "mode": "archive",
        "path": ares_path.display().to_string(),
        "data_dir": directory.path().join("data").display().to_string()
    }))
    .unwrap();
    assert_eq!(native_open["bbs_is_published"], true);
    assert_eq!(native_open["published"], true);
    assert_eq!(native_open["objects"], 1);
    assert_eq!(native_open["published_keys"], json!(published_keys()));
    assert_eq!(native_open["material_keys"].as_array().unwrap().len(), 1);
    assert_eq!(native_open["config"]["layer_height"], "0.28");
    assert_eq!(native_open["config"]["wall_loops"], "4");
    assert!(
        !native_open["metadata"]
            .as_object()
            .unwrap()
            .contains_key("Application")
    );
}

#[test]
fn published_open_strips_metadata_and_reports_overlay() {
    let Some(root) = crate::native_environment::value("ARES_PARITY_ARTIFACT_ROOT") else {
        return;
    };
    let Some(catalog_path) = crate::native_environment::value("ARES_PARITY_PROJECT_PRESET_CATALOG")
    else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("published-open-")
        .tempdir_in(&root)
        .unwrap();
    let Some(native_path) = write_native_published(directory.path(), false) else {
        return;
    };
    let bytes = fs::read(&native_path).unwrap();
    let catalog_json = fs::read_to_string(catalog_path).unwrap();
    let selection = json!({
        "machine": "Creality Ender-3 0.4 nozzle",
        "process": "0.20mm Standard @Creality Ender3 0.4",
        "filaments": ["Generic PLA @Creality"]
    })
    .to_string();
    let overrides = ConfigOverrides::default();
    let imported = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(import_three_mf(
            &bytes,
            LoadStrategy::CHECK_VERSION
                | LoadStrategy::LOAD_MODEL
                | LoadStrategy::LOAD_CONFIG
                | LoadStrategy::LOAD_AUXILIARY,
            ProfileSliceRequest {
                filename: "published.3mf",
                catalog_json: &catalog_json,
                selection_json: &selection,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            },
        ))
        .unwrap();
    assert_eq!(
        imported.info.effective_strategy,
        ares_core::ThreeMfImportDecision::Project
    );
    let session =
        PlaterSession::from_import_with_presets(imported, "published.3mf", &catalog_json).unwrap();
    let report = session.published_open().expect("published open report");
    assert_eq!(report.project_name, "Untitled");
    assert_eq!(report.project_filename, None);
    assert_eq!(report.recent_entry.as_deref(), Some("published.3mf"));
    assert!(report.metadata_stripped);
    assert_eq!(report.pending_published_keys, published_keys());
    assert_eq!(report.pending_material_keys.len(), 1);
    assert!(!report.pending_legacy_process);
    assert_eq!(report.skipped_keys, vec!["missing_key".to_owned()]);
    let expected_notice = "Some published settings could not be applied:\n-missing_key";
    assert!(report.notifications().contains(&expected_notice.to_owned()));
    assert_eq!(report, session.published_open().unwrap());

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let saved_members = members(&saved);
    assert!(saved_members.contains_key("Metadata/project_settings.config"));
    let saved_meta = metadata_items(&saved_members["3D/3dmodel.model"]);
    assert!(saved_meta.contains_key("Application"));
    assert!(saved_meta.contains_key("OrcaSlicer"));
    for key in [
        "orca_published",
        "orca_published_keys",
        "orca_published_material_keys",
        "orca_published_config",
        "orca_published_extruder_layout",
    ] {
        assert!(!saved_meta.contains_key(key), "metadata {key} not stripped");
    }
    let settings =
        String::from_utf8(saved_members["Metadata/project_settings.config"].clone()).unwrap();
    assert!(
        settings.contains("\"layer_height\": \"0.28\""),
        "overlay layer height missing: {settings:.200}"
    );
}
