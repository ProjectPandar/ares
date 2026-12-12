#![cfg(target_os = "linux")]

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn project(fixture: &[u8], key: &str, marker: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[key] = json!(marker);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(fixture: &[u8], name: &str, key: &str, marker: &str, expected_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(fixture, key, marker), name);
    assert!(
        case.native.lines().any(|line| line == expected_line),
        "native marker line {expected_line:?} missing"
    );
    case.compare(GenerationMetadata::default());
}

fn check_filament_start(fixture: &[u8], name: &str, marker: &str, expected_line: &str) {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_start_gcode"] = json!([marker, marker]);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    let project = output.finish().unwrap().into_inner();
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project, name);
    assert!(
        case.native.lines().any(|line| line == expected_line),
        "native marker line {expected_line:?} missing"
    );
    case.compare(GenerationMetadata::default());
}

const PAUSE_FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/validation/cli-exit/custom-gcode/mk4-pause-vars.3mf");
const STOCK_FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const BELT_FIXTURE: &[u8] = include_bytes!(
    "../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots-slot2.3mf"
);

#[test]
fn filament_start_current_ids_initial_slot_on_belt_project() {
    // Single-extruder multi-material non-BBL project: the only object
    // is on filament 2 (slot 1 of filament_map [1, 1]), so the initial
    // filament-start render reads slot 1 / physical extruder 0.
    check_filament_start(
        BELT_FIXTURE,
        "filament-start-current-ids-belt-",
        ";FSX fid=[current_filament_id] eid=[current_extruder_id]\n",
        ";FSX fid=1 eid=0",
    );
}

#[test]
fn pause_current_filament_id_on_mapped_project() {
    check(
        PAUSE_FIXTURE,
        "pause-current-filament-id-mk4-",
        "machine_pause_gcode",
        ";PSX fid=[current_filament_id]\n",
        ";PSX fid=1",
    );
}

#[test]
fn pause_current_extruder_id_on_mapped_project() {
    check(
        PAUSE_FIXTURE,
        "pause-current-extruder-id-mk4-",
        "machine_pause_gcode",
        ";PSX eid=[current_extruder_id]\n",
        ";PSX eid=0",
    );
}

#[test]
fn pause_current_extruder_on_mapped_project() {
    check(
        PAUSE_FIXTURE,
        "pause-current-extruder-mk4-",
        "machine_pause_gcode",
        ";PSX ext=[current_extruder]\n",
        ";PSX ext=1",
    );
}

#[test]
fn pause_current_nozzle_id_on_mapped_project() {
    check(
        PAUSE_FIXTURE,
        "pause-current-nozzle-id-mk4-",
        "machine_pause_gcode",
        ";PSX nid=[current_nozzle_id]\n",
        ";PSX nid=0",
    );
}

#[test]
fn role_change_current_filament_id_on_single_extruder_project() {
    check(
        STOCK_FIXTURE,
        "role-current-filament-id-mk4-",
        "change_extrusion_role_gcode",
        ";RCX fid=[current_filament_id]\n",
        ";RCX fid=0",
    );
}

#[test]
fn role_change_current_extruder_id_on_single_extruder_project() {
    check(
        STOCK_FIXTURE,
        "role-current-extruder-id-mk4-",
        "change_extrusion_role_gcode",
        ";RCX eid=[current_extruder_id]\n",
        ";RCX eid=0",
    );
}

#[test]
fn role_change_current_extruder_on_single_extruder_project() {
    check(
        STOCK_FIXTURE,
        "role-current-extruder-mk4-",
        "change_extrusion_role_gcode",
        ";RCX ext=[current_extruder]\n",
        ";RCX ext=0",
    );
}
