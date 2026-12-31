//! S5.1: exported published 3MF texts and members match the three files written by
//! the OrcaSlicer 2.5.5 window for the same projects, presets and ticks.

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use ares_core::{
    ConfigOverrides, GuiProfileSliceRequest, LoadStrategy, PlatePictureSet, PlatePictures,
    PlaterSession, ProfileSliceRequest, PublishedMaterialEntry, ThumbnailData, import_three_mf,
};
use serde_json::{Value, json};

use super::published_metadata_xml::{metadata_name, push_reference};

const KEYS: [&str; 5] = [
    "orca_published",
    "orca_published_keys",
    "orca_published_material_keys",
    "orca_published_config",
    "orca_published_extruder_layout",
];

fn window_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/published-window")
        .join(name)
}

fn repo_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn catalog() -> Option<String> {
    let path = crate::native_environment::value("ARES_PARITY_PROJECT_PRESET_CATALOG")?;
    fs::read_to_string(path).ok()
}

fn open_project(catalog_json: &str, path: &Path) -> PlaterSession {
    let filename = path.file_name().unwrap().to_str().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let imported = runtime
        .block_on(import_three_mf(
            &fs::read(path).unwrap(),
            LoadStrategy::CHECK_VERSION
                | LoadStrategy::LOAD_MODEL
                | LoadStrategy::LOAD_CONFIG
                | LoadStrategy::LOAD_AUXILIARY,
            ProfileSliceRequest {
                filename,
                catalog_json,
                selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
                plate: None,
                overrides: &ConfigOverrides::default(),
                placement: ares_core::Placement::None,
            },
        ))
        .unwrap();
    PlaterSession::from_import_with_presets(imported, filename, catalog_json, &[]).unwrap()
}

fn pictures() -> PlatePictures {
    let image = |seed: u8| {
        let pixels = (0u32..512 * 512 * 4)
            .map(|index| index.wrapping_add(u32::from(seed)) as u8)
            .collect();
        ThumbnailData::new(512, 512, pixels).unwrap()
    };
    PlatePictures {
        plates: vec![PlatePictureSet {
            plate: 1,
            primary: image(1),
            no_light: image(2),
            top: image(3),
            pick: image(4),
        }],
    }
}

fn export_with_profiles(
    session: &PlaterSession,
    catalog_json: &str,
    keys: &[String],
    entries: &[PublishedMaterialEntry],
) -> Vec<u8> {
    let opened = session.opened_presets().unwrap();
    let selection = json!({
        "machine": opened.printer.name,
        "process": opened.process.name,
        "filaments": opened.filaments.iter().map(|filament| filament.name.clone()).collect::<Vec<_>>(),
    })
    .to_string();
    let overrides = ConfigOverrides::from_json(br#"{"layer_height":"0.24"}"#).unwrap();
    session
        .export_published_3mf_with_profiles(
            GuiProfileSliceRequest(ProfileSliceRequest {
                filename: "published-window.3mf",
                catalog_json,
                selection_json: &selection,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            }),
            keys,
            entries,
            Some(&pictures()),
        )
        .unwrap()
        .archive
}

fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            (file.name().to_owned(), data)
        })
        .collect()
}

fn metadata(bytes: &[u8]) -> BTreeMap<String, String> {
    let archive = members(bytes);
    let model = &archive["3D/3dmodel.model"];
    let mut reader = quick_xml::Reader::from_reader(model.as_slice());
    let mut buffer = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut result = BTreeMap::new();
    loop {
        match reader.read_event_into(&mut buffer).unwrap() {
            quick_xml::events::Event::Start(element) if element.name().as_ref() == b"metadata" => {
                current = Some((metadata_name(&element), String::new()));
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
                    push_reference(value, &reference);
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
        buffer.clear();
    }
    result
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    (
        u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
        u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
    )
}

fn material_entries(metadata: &BTreeMap<String, String>) -> Vec<PublishedMaterialEntry> {
    let values: Vec<Value> =
        serde_json::from_str(&metadata["orca_published_material_keys"]).unwrap();
    values
        .into_iter()
        .map(|value| {
            let material = &value["material"];
            let string = |key: &str| material[key].as_str().unwrap().to_owned();
            PublishedMaterialEntry {
                filament_type: string("filament_type"),
                filament_vendor: string("filament_vendor"),
                filament_id: string("filament_id"),
                setting_id: string("setting_id"),
                preset_name: string("name"),
                slot: value["slot"].as_i64().unwrap() as i32,
                keys: serde_json::from_value(value["keys"].clone()).unwrap(),
                full: value["full"].as_bool().unwrap(),
                full_keys: serde_json::from_value(value["full_keys"].clone()).unwrap(),
                publish_type: value["publish_type"].as_bool().unwrap(),
                publish_type_value: value["type"].as_str().unwrap().to_owned(),
                publish_color: value["publish_color"].as_bool().unwrap(),
                color: value["color"].as_str().unwrap().to_owned(),
                mixed_placeholder: false,
            }
        })
        .collect()
}

fn assert_matches_original(name: &str, archive: &[u8]) {
    let original = fs::read(window_path(name)).unwrap();
    let original_metadata = metadata(&original);
    let exported_metadata = metadata(archive);
    for key in KEYS {
        assert_eq!(
            exported_metadata.get(key),
            original_metadata.get(key),
            "{name} {key} differs"
        );
    }
    let original_members = members(&original);
    let exported_members = members(archive);
    let original_names: Vec<_> = original_members.keys().cloned().collect();
    let exported_names: Vec<_> = exported_members.keys().cloned().collect();
    assert_eq!(exported_names, original_names, "{name} archive members");
    for (member, original_bytes) in &original_members {
        if member.ends_with(".png") {
            assert_eq!(
                png_size(&exported_members[member]),
                png_size(original_bytes),
                "{name} {member} picture size"
            );
        }
    }
}

#[test]
fn published_window_brim_off_matches_source_texts_and_members() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let original = fs::read(window_path("brim-off.published.3mf")).unwrap();
    let original_metadata = metadata(&original);
    let keys: Vec<String> =
        serde_json::from_str(&original_metadata["orca_published_keys"]).unwrap();
    let entries = material_entries(&original_metadata);
    let session = open_project(
        &catalog_json,
        &repo_path("tests/parity/type1-generated-footprint/brim-off.3mf"),
    );
    let archive = export_with_profiles(&session, &catalog_json, &keys, &entries);
    assert_matches_original("brim-off.published.3mf", &archive);
}

#[test]
fn published_window_full_matches_source_texts_and_members() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let original = fs::read(window_path("full.published.3mf")).unwrap();
    let original_metadata = metadata(&original);
    let keys: Vec<String> =
        serde_json::from_str(&original_metadata["orca_published_keys"]).unwrap();
    let entries = material_entries(&original_metadata);
    let session = open_project(
        &catalog_json,
        &repo_path("tests/parity/type1-generated-footprint/brim-off.3mf"),
    );
    let archive = export_with_profiles(&session, &catalog_json, &keys, &entries);
    assert_matches_original("full.published.3mf", &archive);
}

#[test]
fn published_window_mixed_matches_source_texts_and_members() {
    let Some(catalog_json) = catalog() else {
        return;
    };
    let original = fs::read(window_path("mixed.published.3mf")).unwrap();
    let original_metadata = metadata(&original);
    let keys: Vec<String> =
        serde_json::from_str(&original_metadata["orca_published_keys"]).unwrap();
    let entries = material_entries(&original_metadata);
    let session = open_project(
        &catalog_json,
        &repo_path("tests/parity/mixed-filament-runtime/alternating.3mf"),
    );
    let archive = export_with_profiles(&session, &catalog_json, &keys, &entries);
    assert_matches_original("mixed.published.3mf", &archive);
}
