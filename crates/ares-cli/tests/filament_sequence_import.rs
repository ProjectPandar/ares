use ares_core::{load_project, project_config_substitutions};
use std::io::{Cursor, Read, Write};

const SOURCE: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");
const SEQUENCES: &str = "Metadata/filament_sequence.json";

fn archive_variant(removed: Option<&str>, sequences: Option<&str>) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        if Some(entry.name()) == removed {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == SEQUENCES
            && let Some(text) = sequences
        {
            bytes = text.as_bytes().to_vec();
        }
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn filament_sequence_without_nozzle_sequence_loads() {
    load_project(archive_variant(
        None,
        Some(r#"{"plate_1":{"sequence":[1]}}"#),
    ))
    .unwrap();
}

#[test]
fn filament_sequence_accepts_dynamic_key_and_ignores_unrelated_members() {
    for text in [
        r#"{"plate_1":{"filament_sequence":[0,1],"nozzle_sequence":[0],"optimal_assignment":[1,-1]}}"#,
        r#"{"plate_1":{"sequence":[],"nozzle_sequence":[]},"plate_2":{"sequence":["invalid"],"nozzle_sequence":[]},"other":false}"#,
        r#"{"plate_1":false}"#,
        r#"{"plate_1":{"sequence":["ignored"],"nozzle_sequence":null}}"#,
        r#"{"plate_1":{"filament_sequence":null,"sequence":["ignored"],"nozzle_sequence":[]}}"#,
        r#"{"plate_1":{"sequence":[],"nozzle_sequence":[],"optimal_assignment":false}}"#,
        "null",
    ] {
        load_project(archive_variant(None, Some(text))).unwrap();
    }
}

#[test]
fn malformed_sequence_json_and_invalid_array_items_fail_import() {
    for text in [
        "{",
        "",
        r#"{"plate_1":{"sequence":["invalid"],"nozzle_sequence":[]}}"#,
        r#"{"plate_1":{"sequence":[],"nozzle_sequence":[false]}}"#,
        r#"{"plate_1":{"sequence":[],"nozzle_sequence":[],"optimal_assignment":[null]}}"#,
    ] {
        let error = load_project(archive_variant(None, Some(text))).unwrap_err();
        assert!(error.to_string().contains("filament sequences"), "{error}");
    }
}

#[test]
fn optional_project_metadata_entries_may_be_absent() {
    for path in [
        SEQUENCES,
        "Metadata/slice_info.config",
        "Metadata/model_settings.config",
        "Metadata/project_settings.config",
    ] {
        let input = archive_variant(Some(path), None);
        let project = load_project(&input).unwrap();
        assert!(
            !project.objects().is_empty(),
            "geometry survives absent {path}"
        );
        if path == "Metadata/model_settings.config" {
            assert!(project.plates().is_empty());
        }
        if path == "Metadata/project_settings.config" {
            assert!(project_config_substitutions(&input).unwrap().is_empty());
        }
    }
}
