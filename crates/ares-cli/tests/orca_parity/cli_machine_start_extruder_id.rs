#![cfg(target_os = "linux")]

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const MARKER: &str =
    ";MSX eid=[current_extruder_id] fid=[current_filament_id] ext=[current_extruder]\n";

fn project(fixture: &[u8]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            let start = settings["machine_start_gcode"].as_str().unwrap_or_default();
            settings["machine_start_gcode"] = json!(format!("{MARKER}{start}"));
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(fixture: &[u8], name: &str, expected_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(fixture), name);
    assert!(
        case.native.lines().any(|line| line == expected_line),
        "native marker line {expected_line:?} missing"
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn machine_start_current_extruder_id_on_single_extruder_project() {
    check(
        include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf"),
        "machine-start-current-extruder-id-mk4-",
        ";MSX eid=0 fid=0 ext=0",
    );
}

#[test]
fn machine_start_current_extruder_id_on_mapped_project() {
    check(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf"),
        "machine-start-current-extruder-id-h2d-",
        ";MSX eid=1 fid=0 ext=0",
    );
}
