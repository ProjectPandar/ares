use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use std::io::{Cursor, Write};

const J1_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-collision-volumes/j1-per-extruder.3mf");
const SPIRAL_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/arachne-alternate-extra-wall/spiral-off.3mf");

fn patched_project(project: &[u8], overrides: &[(&str, serde_json::Value)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            for (key, value) in overrides {
                config[*key] = value.clone();
            }
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn pre_layer_zero_priming_z_uses_writer_first_layer_feedrate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(J1_PROJECT, &[("enable_prime_tower", "1".into())]);
    let case = NativeCase::slice(&runner, &project, "z-travel-writer-first-layer-");
    let before_layer_change = case
        .native
        .split_once(";LAYER_CHANGE\n")
        .expect("native output contains layer change")
        .0;
    assert!(
        before_layer_change.contains("G1 Z.2 F14400\n"),
        "expected pre-layer-0 priming Z move at initial_layer_travel_speed (F14400)"
    );
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn explicit_travel_speed_z_with_multitool_ramming_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        J1_PROJECT,
        &[
            ("enable_prime_tower", "1".into()),
            ("travel_speed_z", "12".into()),
            ("filament_multitool_ramming", serde_json::json!(["1", "1"])),
            (
                "filament_multitool_ramming_volume",
                serde_json::json!(["15", "20"]),
            ),
            (
                "filament_multitool_ramming_flow",
                serde_json::json!(["12", "18"]),
            ),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "z-travel-explicit-multitool-ram-");
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn layer_one_spiral_z_uses_normal_travel_feedrate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        SPIRAL_PROJECT,
        &[
            ("spiral_mode", "1".into()),
            ("travel_speed_z", "0".into()),
            ("travel_speed", "150".into()),
            ("initial_layer_travel_speed", "50%".into()),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "z-travel-spiral-layer-one-");
    assert!(
        case.native.contains("G1 Z.2 F4500\n"),
        "expected layer-0 spiral Z move at initial_layer_travel_speed (F4500)"
    );
    assert!(
        case.native.contains("G1 Z.4 F9000\n"),
        "expected layer-1 spiral Z move at normal travel_speed (F9000)"
    );
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}
