#![cfg(target_os = "linux")]

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/support-caps-toolchange.3mf");
const TWO_HEAD_FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");
const PROBE: &str = ";PROBE ce={current_extruder} cf={current_filament_id} eid={current_extruder_id} nid={current_nozzle_id} fid={filament_extruder_id} hot={current_hotend} layer={layer_num}\n";
const INITIAL_END: &str = ";PROBE ce=0 cf=0 eid=0 nid=0 fid=0 hot=-1 layer=-1";
const INITIAL_TWO_HEAD_END: &str = ";PROBE ce=0 cf=0 eid=0 nid=0 fid=1 hot=-1 layer=-1";

fn project(fixture: &[u8], tower: bool, support_first: bool) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_end_gcode"] = json!([PROBE, PROBE]);
            if support_first {
                settings["filament_is_support"] = json!(["1", "0"]);
            }
            if !tower {
                settings["enable_prime_tower"] = json!("0");
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(name: &str, fixture: &[u8], tower: bool, support_first: bool, expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(fixture, tower, support_first), name);
    let first = case
        .native
        .lines()
        .find(|line| line.starts_with(";PROBE "))
        .expect("native first filament-end probe");
    assert_eq!(first, expected, "native initial filament-end ids");
    case.compare(GenerationMetadata::default());
}

#[test]
fn initial_filament_end_ids_with_tower() {
    check(
        "initial-filament-end-tower-",
        FIXTURE,
        true,
        false,
        INITIAL_END,
    );
}

#[test]
fn initial_filament_end_ids_without_tower() {
    check(
        "initial-filament-end-tower-off-",
        FIXTURE,
        false,
        false,
        INITIAL_END,
    );
}

#[test]
fn initial_filament_end_ids_two_heads_with_tower() {
    check(
        "initial-filament-end-two-heads-tower-",
        TWO_HEAD_FIXTURE,
        true,
        true,
        INITIAL_TWO_HEAD_END,
    );
}

#[test]
fn initial_filament_end_ids_two_heads_without_tower() {
    check(
        "initial-filament-end-two-heads-tower-off-",
        TWO_HEAD_FIXTURE,
        false,
        true,
        INITIAL_TWO_HEAD_END,
    );
}
