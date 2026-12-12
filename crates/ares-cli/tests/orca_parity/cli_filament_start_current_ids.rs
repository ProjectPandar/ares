#![cfg(target_os = "linux")]

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn project(fixture: &[u8], marker: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            let mut starts = settings["filament_start_gcode"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let first = starts
                .first()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if starts.is_empty() {
                starts.push(json!(marker));
            } else {
                starts[0] = json!(format!("{marker}{first}"));
            }
            settings["filament_start_gcode"] = Value::Array(starts);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(fixture: &[u8], name: &str, marker: &str, expected_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(fixture, marker), name);
    assert!(
        case.native.lines().any(|line| line == expected_line),
        "native marker line {expected_line:?} missing"
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn filament_start_current_filament_id_on_single_extruder_project() {
    check(
        include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf"),
        "filament-start-current-filament-id-mk4-",
        ";FSX fid=[current_filament_id]\n",
        ";FSX fid=0",
    );
}

#[test]
fn filament_start_current_extruder_id_on_single_extruder_project() {
    check(
        include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf"),
        "filament-start-current-extruder-id-mk4-",
        ";FSX eid=[current_extruder_id]\n",
        ";FSX eid=0",
    );
}

#[test]
fn filament_start_current_extruder_on_single_extruder_project() {
    check(
        include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf"),
        "filament-start-current-extruder-mk4-",
        ";FSX ext=[current_extruder]\n",
        ";FSX ext=0",
    );
}

#[test]
fn filament_start_current_ids_on_mapped_project() {
    check(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf"),
        "filament-start-current-ids-h2d-",
        ";FSX fid=[current_filament_id] eid=[current_extruder_id] ext=[current_extruder]\n",
        ";FSX fid=0 eid=1 ext=0",
    );
}
