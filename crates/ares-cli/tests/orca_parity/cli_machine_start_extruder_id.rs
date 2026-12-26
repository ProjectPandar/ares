#![cfg(target_os = "linux")]

use std::fs;
use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    native_wall_clock::result_comparison_bytes,
    runner::{application, native_api_cli::NativeCase},
};

const MARKER: &str =
    ";MSX eid=[current_extruder_id] fid=[current_filament_id] ext=[current_extruder]\n";

fn project_with_gcodes(fixture: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, prefix) in edits {
                let existing = settings[*key].as_str().unwrap_or_default();
                settings[*key] = json!(format!("{prefix}{existing}"));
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

fn project(fixture: &[u8]) -> Vec<u8> {
    project_with_gcodes(fixture, &[("machine_start_gcode", MARKER)])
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

#[test]
fn machine_start_rejects_post_start_and_toolchange_placeholders() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture =
        include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");

    // `GCode.cpp:4380`: `machine_start_gcode` runs without post-start or
    // toolchange DynamicConfig overrides (`max_layer_z`, `next_extruder`, `next_hotend`).
    for (tag, snippet) in [
        ("max-layer-z", "; [max_layer_z]\n"),
        ("next-extruder", "; [next_extruder]\n"),
        ("next-hotend", "; [next_hotend]\n"),
    ] {
        let artifacts = tempfile::Builder::new()
            .prefix(&format!("machine-start-scope-{tag}-"))
            .tempdir()
            .unwrap();
        let input = artifacts.path().join("input.3mf");
        fs::write(
            &input,
            project_with_gcodes(fixture, &[("machine_start_gcode", snippet)]),
        )
        .unwrap();
        let native = runner.custom_gcode_reference(&input).unwrap();
        assert!(
            String::from_utf8_lossy(&native.stderr).contains("Variable does not exist"),
            "Native must reject {snippet:?}: {:?}",
            String::from_utf8_lossy(&native.stderr)
        );
        let output = application::cli_command()
            .args(["slice", "-o"])
            .arg(artifacts.path().join("plate_1.gcode"))
            .arg(&input)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(156),
            "{tag}: Ares must fail with exit 156"
        );
        assert_eq!(output.stdout, native.stdout, "{tag}: stdout differs");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&native.stderr),
            "{tag}: stderr differs"
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(artifacts.path().join("result.json")).unwrap()),
            result_comparison_bytes(&native.result_json),
            "{tag}: result.json differs"
        );
    }

    // Positive control: `machine_end_gcode` still exposes `max_layer_z` (`GCode.cpp:4856`).
    let end_case = NativeCase::slice_live(
        &runner,
        &project_with_gcodes(
            fixture,
            &[("machine_end_gcode", ";END_MAX_Z=[max_layer_z]\n")],
        ),
        "machine-end-max-layer-z-",
    );
    assert!(
        end_case
            .native
            .lines()
            .any(|line| line.starts_with(";END_MAX_Z=")),
        "native machine_end_gcode marker missing"
    );
    end_case.compare(GenerationMetadata::default());
}
