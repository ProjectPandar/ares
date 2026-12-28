//! `OrcaSlicer.cpp:3516-3560,3778-3783` and
//! `PrintConfig.cpp:11855-12045`: filament self-index column mapping through
//! refresh, variant-list gathering and other per-variant options.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, repo_root},
};

fn rewrite_self_index(source: &[u8], index: &[&str]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for member in 0..archive.len() {
        let mut entry = archive.by_index(member).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_self_index"] = json!(index);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn header<'a>(gcode: &'a str, key: &str) -> &'a str {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("missing header {key}"))
}

fn check(label: &str, index: &[&str], variant: &str, temperature: &str, retraction: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = std::fs::read(
        repo_root().join("tests/parity/per-head-retraction-column/x2d_pla_direct_nozzle_slot.3mf"),
    )
    .unwrap();
    let project = rewrite_self_index(&source, index);
    let case = NativeCase::slice(&runner, &project, &format!("self-index-{label}-"));
    assert_eq!(
        header(&case.native, "filament_extruder_variant"),
        variant,
        "{label} Native variant premise"
    );
    assert_eq!(
        header(&case.native, "nozzle_temperature"),
        temperature,
        "{label} Native temperature premise"
    );
    assert_eq!(
        header(&case.native, "filament_retraction_length"),
        retraction,
        "{label} Native retraction premise"
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 28, 0, 0, 0,
    ));
}

#[test]
fn ordered_self_index_matches_native() {
    check(
        "ordered",
        &["1", "2"],
        "\"Direct Drive Standard\";\"Direct Drive Standard\"",
        "220,220",
        "0.4,0.4",
    );
}

#[test]
fn swapped_self_index_matches_native() {
    check(
        "swapped",
        &["2", "1"],
        "\"Direct Drive Standard\";\"Direct Drive E3D High Flow\"",
        "220,220",
        "0.4,0.4",
    );
}

#[test]
fn doubled_self_index_matches_native() {
    check(
        "doubled",
        &["1", "1"],
        "\"Direct Drive Standard\";\"Direct Drive Standard\"",
        "220,220",
        "0.4,0.4",
    );
}

#[test]
fn out_of_range_self_index_matches_native() {
    check(
        "out-of-range",
        &["3", "1"],
        "\"Direct Drive Standard\";\"Direct Drive Standard\"",
        "220,220",
        "0.4,0.4",
    );
}
