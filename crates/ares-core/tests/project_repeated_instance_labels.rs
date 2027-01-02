//! Repeated `identify_id` in an opened project (`bbs_3mf.cpp:2466-2500`,
//! `Model.hpp:1433-1448`, `bbs_3mf.cpp:8610-8613,8859-8862`): the window session
//! gives repeated loaded labels fresh numbers; the command-line loader keeps them.

use std::io::{Cursor, Read, Write};

use ares_core::{
    Clipboard, ConfigOverrides, GenerationMetadata, Placement, PlaterSession, PlaterSlice,
    ProfileSliceRequest, SlicerContext, slice_plater_plate, slice_plater_with_profiles,
    slice_with_profiles_processed,
};
use zip::write::SimpleFileOptions;

const BRIM_EARS: &[u8] =
    include_bytes!("../../../tests/parity/per-object-skirt-brim-types/brim-ears.3mf");
const X1C_TWO_SLOTS: &[u8] =
    include_bytes!("../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");

fn unzip(archive: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut entries = std::collections::BTreeMap::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        entries.insert(entry.name().to_owned(), bytes);
    }
    entries
}

fn zip(entries: std::collections::BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, bytes) in entries {
        output.start_file(name, options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn str_from(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn json_bytes(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

fn identify_ids(archive: &[u8]) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut text = String::new();
    zip.by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text.match_indices("key=\"identify_id\" value=\"")
        .map(|(start, marker)| {
            let rest = &text[start + marker.len()..];
            rest[..rest.find('"').unwrap()].to_owned()
        })
        .collect()
}

fn duplicate_x1c() -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(X1C_TWO_SLOTS)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replace(
                    "key=\"identify_id\" value=\"69\"",
                    "key=\"identify_id\" value=\"88\"",
                )
                .into_bytes();
        }
        output.start_file(entry.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn slice_session_with(session: &mut PlaterSession, overrides: &ConfigOverrides) -> Vec<u8> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, || {
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap()
                    .block_on(slice_plater_plate(
                        session,
                        PlaterSlice {
                            plate: Some(1),
                            overrides,
                            validate_print: true,
                        },
                        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
                        SlicerContext::new(0),
                    ))
                    .unwrap()
                    .gcode
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

fn slice_session(session: &mut PlaterSession) -> Vec<u8> {
    slice_session_with(session, &ConfigOverrides::default())
}

fn profile_slice(session: &mut PlaterSession, filename: &str) -> Vec<u8> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, || {
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap()
                    .block_on(slice_plater_with_profiles(
                        session,
                        ProfileSliceRequest {
                            filename,
                            catalog_json: r#"{"vendors":[],"imports":[]}"#,
                            selection_json: r#"{"from_project":true}"#,
                            plate: Some(1),
                            overrides: &ConfigOverrides::default(),
                            placement: Placement::None,
                        },
                        true,
                        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
                        SlicerContext::new(0),
                    ))
                    .unwrap()
                    .gcode
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

fn profile_slice_direct(bytes: &[u8], filename: &str) -> Vec<u8> {
    let bytes = bytes.to_vec();
    let filename = filename.to_owned();
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, || {
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap()
                    .block_on(slice_with_profiles_processed(
                        &bytes,
                        ProfileSliceRequest {
                            filename: &filename,
                            catalog_json: r#"{"vendors":[],"imports":[]}"#,
                            selection_json: r#"{"from_project":true}"#,
                            plate: Some(1),
                            overrides: &ConfigOverrides::default(),
                            placement: Placement::None,
                        },
                        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
                        SlicerContext::new(0),
                    ))
                    .unwrap()
                    .gcode
            })
            .unwrap()
            .join()
            .unwrap()
    })
}

fn label_header(gcode: &[u8]) -> String {
    String::from_utf8_lossy(gcode)
        .lines()
        .find_map(|line| line.strip_prefix("; model label id: ").map(str::to_owned))
        .unwrap()
}

#[test]
fn repeated_saved_labels_are_unique_in_saved_project_and_gcode() {
    let mut session = PlaterSession::load(duplicate_x1c()).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(identify_ids(&saved), ["88", "89"]);
    let gcode = slice_session(&mut session);
    assert_eq!(label_header(&gcode), "88,89");
    assert!(
        String::from_utf8_lossy(&gcode).contains("; start printing object, unique label id: 89")
    );
    assert_eq!(
        label_header(&profile_slice(&mut session, "repeated.3mf")),
        "88,89"
    );
}

#[test]
fn profile_slice_keeps_project_values_and_unique_labels() {
    let mut entries = unzip(X1C_TWO_SLOTS);
    let settings = str_from(&entries["Metadata/project_settings.config"]);
    let mut config: serde_json::Value = serde_json::from_str(&settings).unwrap();
    config["wall_loops"] = serde_json::Value::String("3".to_owned());
    config["different_settings_to_system"] = serde_json::json!(["wall_loops", "", "", ""]);
    entries.insert(
        "Metadata/project_settings.config".to_owned(),
        json_bytes(&config.to_string()),
    );
    let bytes = zip(entries);
    let mut session = PlaterSession::load(bytes.clone()).unwrap();
    let raw = slice_session(&mut session);
    let profile = profile_slice(&mut session, "x1c-two-slots.3mf");
    let direct = profile_slice_direct(&bytes, "x1c-two-slots.3mf");
    assert_eq!(label_header(&raw), "69,88");
    assert_eq!(label_header(&profile), "69,88");
    assert!(String::from_utf8_lossy(&raw).contains("; wall_loops = 3\n"));
    assert_eq!(
        profile, direct,
        "the session labels keep the profile slice byte-identical"
    );
}

#[test]
fn brim_ears_keeps_the_first_saved_label_and_allocates_the_repeated_one() {
    let session = PlaterSession::load(BRIM_EARS.to_vec()).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(identify_ids(&saved), ["14", "15"]);
}

#[test]
fn unique_saved_labels_stay_unchanged() {
    let mut session = PlaterSession::load(X1C_TWO_SLOTS.to_vec()).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(identify_ids(&saved), ["88", "69"]);
    let gcode = slice_session(&mut session);
    assert_eq!(label_header(&gcode), "69,88");
}

#[test]
fn objects_added_later_do_not_collide_with_fresh_labels() {
    let mut session = PlaterSession::load(duplicate_x1c()).unwrap();
    session
        .clone_objects(&[(0, 0)], 1, None, &mut Clipboard::default())
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let ids = identify_ids(&saved);
    assert_eq!(
        ids.iter().collect::<std::collections::BTreeSet<_>>().len(),
        ids.len()
    );
    assert!(
        ids.iter().any(|id| id == "90"),
        "clone takes a fresh id: {ids:?}"
    );
}
