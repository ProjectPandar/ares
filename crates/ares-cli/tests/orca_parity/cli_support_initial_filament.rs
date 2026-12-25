#![cfg(target_os = "linux")]

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");

fn project(tower: bool, first_layer_height: &str, z_offset: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_is_support"] = json!(["1", "0"]);
            settings["enable_prime_tower"] = json!(if tower { "1" } else { "0" });
            settings["initial_layer_print_height"] = json!(first_layer_height);
            settings["z_hop"] = json!(["0.4", "0.4", "0.4", "0.4"]);
            settings["z_offset"] = json!(z_offset);
            settings["change_filament_gcode"] = json!(";CF\n");
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(name: &str, tower: bool, first_layer_height: &str, z_offset: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(tower, first_layer_height, z_offset), name);
    case.compare(GenerationMetadata::default());
}

#[test]
fn bbl_support_initial_filament_without_tower() {
    check("support-initial-no-tower-", false, "0.3", "0");
}

#[test]
fn bbl_support_initial_filament_with_tower() {
    check("support-initial-tower-", true, "0.3", "0");
}

#[test]
fn bbl_support_initial_filament_with_tower_equal_z_hop_and_first_layer() {
    check("support-initial-tower-equal-hop-", true, "0.4", "0");
}

#[test]
fn bbl_support_initial_filament_with_z_offset() {
    check("support-initial-z-offset-", true, "0.3", "0.1");
}
