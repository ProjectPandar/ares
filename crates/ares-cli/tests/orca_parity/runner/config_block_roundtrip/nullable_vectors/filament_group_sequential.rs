use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;
use serde_json::json;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BY_OBJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/by-object.3mf"
));
const BY_LAYER: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/by-layer.3mf"
));

#[test]
fn h2c_sequential_grouping_remaps_the_shared_filament_for_both_objects() {
    compare("h2c-auto-flush-by-object-", BY_OBJECT, "by object");
}

#[test]
fn h2c_sequential_grouping_by_layer_control_retains_the_same_assignment() {
    compare("h2c-auto-flush-by-layer-", BY_LAYER, "by layer");
}

#[test]
fn norack_sequential_auto_for_match_publishes_static_maps() {
    let input = edited_project(BY_OBJECT, ["1", "1"], "Auto For Match", None);
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice(&runner, &input, "norack-auto-match-by-object-");
    for expected in [
        "; print_sequence = by object",
        "; extruder_max_nozzle_count = 1,1",
        "; filament_map_mode = Auto For Match",
        "; filament_map = 2,2",
        "; filament_nozzle_map = 1,1",
        "; filament_volume_map = 0,0",
    ] {
        assert!(
            case.native.lines().any(|line| line == expected),
            "{expected}"
        );
    }
    for object in ["cube-1.stl", "cube-2.stl"] {
        assert!(
            case.native
                .contains(&format!("; printing object {object} "))
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

#[test]
fn norack_sequential_tpu_split_publishes_static_maps() {
    let input = edited_project(
        BY_OBJECT,
        ["1", "1"],
        "Auto For Match",
        Some(["TPU", "TPU"]),
    );
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice(&runner, &input, "norack-auto-match-by-object-tpu-");
    for expected in [
        "; print_sequence = by object",
        "; extruder_max_nozzle_count = 1,1",
        "; filament_map_mode = Auto For Match",
        "; filament_type = TPU;TPU",
        "; filament_map = 2,2",
        "; filament_map_2 = 1,1",
        "; filament_nozzle_map = 1,0",
        "; filament_volume_map = 0,0",
    ] {
        assert!(
            case.native.lines().any(|line| line == expected),
            "{expected}"
        );
    }
    for object in ["cube-1.stl", "cube-2.stl"] {
        assert!(
            case.native
                .contains(&format!("; printing object {object} "))
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

#[test]
fn h2c_sequential_manual_keeps_configured_maps() {
    let input = edited_project(BY_OBJECT, ["1", "6"], "Manual", None);
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice(&runner, &input, "h2c-manual-by-object-");
    for expected in [
        "; print_sequence = by object",
        "; extruder_max_nozzle_count = 1,6",
        "; filament_map_mode = Manual",
        "; filament_map = 1,2",
        "; filament_map_2 = 0,1",
        "; filament_nozzle_map = 0,1",
        "; filament_volume_map = 0,0",
    ] {
        assert!(
            case.native.lines().any(|line| line == expected),
            "{expected}"
        );
    }
    for object in ["cube-1.stl", "cube-2.stl"] {
        assert!(
            case.native
                .contains(&format!("; printing object {object} "))
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

fn edited_project(
    source: &[u8],
    max_nozzles: [&str; 2],
    mode: &str,
    filament_type: Option<[&str; 2]>,
) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        match file.name() {
            "Metadata/project_settings.config" => {
                let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                settings["extruder_max_nozzle_count"] = json!(max_nozzles);
                settings["filament_map_mode"] = json!(mode);
                if let Some(kind) = filament_type {
                    settings["filament_type"] = json!(kind);
                }
                bytes = serde_json::to_vec(&settings).unwrap();
            }
            "Metadata/model_settings.config" => {
                bytes = String::from_utf8(bytes)
                    .unwrap()
                    .replace("value=\"Auto For Flush\"", &format!("value=\"{mode}\""))
                    .into_bytes();
            }
            _ => {}
        }
        output
            .start_file(
                file.name(),
                SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn compare(prefix: &str, project: &[u8], sequence: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice(&runner, project, prefix);
    for expected in [
        format!("; print_sequence = {sequence}"),
        "; filament_map = 2,2".to_owned(),
        "; filament_nozzle_map = 1,1".to_owned(),
    ] {
        assert!(
            case.native.lines().any(|line| line == expected),
            "{expected}"
        );
    }
    for object in ["cube-1.stl", "cube-2.stl"] {
        assert!(
            case.native
                .contains(&format!("; printing object {object} "))
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}
