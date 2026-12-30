//! Repeated `identify_id` in an opened project (`bbs_3mf.cpp:2466-2500`,
//! `Model.hpp:1433-1448`, `bbs_3mf.cpp:8610-8613,8859-8862`).

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, GenerationMetadata, SlicerContext, export_project_3mf, load_project,
    slice_project_plate_validated,
};
use zip::write::SimpleFileOptions;

const BRIM_EARS: &[u8] =
    include_bytes!("../../../tests/parity/per-object-skirt-brim-types/brim-ears.3mf");
const X1C_TWO_SLOTS: &[u8] =
    include_bytes!("../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");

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

fn label_header(gcode: &[u8]) -> String {
    String::from_utf8_lossy(gcode)
        .lines()
        .find_map(|line| line.strip_prefix("; model label id: ").map(str::to_owned))
        .unwrap()
}

fn start_labels(gcode: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(gcode)
        .lines()
        .filter_map(|line| {
            line.strip_prefix("; start printing object, unique label id: ")
                .map(str::to_owned)
        })
        .collect()
}

fn slice(bytes: &[u8]) -> Vec<u8> {
    let bytes = bytes.to_vec();
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
                .block_on(slice_project_plate_validated(
                    bytes,
                    GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
                    Some(1),
                    &ConfigOverrides::default(),
                    SlicerContext::new(0),
                ))
                .unwrap()
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn repeated_saved_labels_get_fresh_source_allocations() {
    let project = load_project(BRIM_EARS).unwrap();
    let saved = export_project_3mf(&project).unwrap();
    assert_eq!(identify_ids(&saved), ["14", "12"]);
}

#[test]
fn repeated_saved_labels_are_unique_in_gcode() {
    let gcode = slice(&duplicate_x1c());
    assert_eq!(label_header(&gcode), "12,88");
    let mut starts = start_labels(&gcode);
    starts.sort();
    starts.dedup();
    assert_eq!(starts, ["12", "88"]);
}

#[test]
fn unique_saved_labels_stay_unchanged() {
    let project = load_project(X1C_TWO_SLOTS).unwrap();
    let saved = export_project_3mf(&project).unwrap();
    assert_eq!(identify_ids(&saved), ["88", "69"]);
    let gcode = slice(X1C_TWO_SLOTS);
    assert_eq!(label_header(&gcode), "69,88");
}
