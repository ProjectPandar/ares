use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use std::io::{Cursor, Write};

const H2D_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-cross-head-ramming-rate/h2d-changed.3mf");
const H2C_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-cross-head-ramming-rate/h2c-changed.3mf");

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
            // Linearize spiral lift (`GCodeWriter.cpp:1218-1226`) so the
            // lift's X/Y coordinates directly observe `GCodeWriter::m_pos`.
            config["enable_arc_fitting"] = "disabled".into();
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
fn h2d_type1_nozzle_change_ramming_travel_time_preserves_writer_xy() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        H2D_PROJECT,
        &[(
            "filament_ramming_travel_time",
            serde_json::json!(["0.5", "0.5"]),
        )],
    );
    let case = NativeCase::slice(&runner, &project, "h2d-nc-ram-tt-");
    assert!(case.native.contains("; NOZZLE_CHANGE_END OF"));
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn h2c_type1_nozzle_change_ramming_travel_time_nc_preserves_writer_xy() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        H2C_PROJECT,
        &[
            (
                "filament_ramming_volumetric_speed",
                serde_json::json!(["10", "16"]),
            ),
            (
                "filament_ramming_volumetric_speed_nc",
                serde_json::json!(["8", "14"]),
            ),
            (
                "filament_ramming_travel_time",
                serde_json::json!(["0.6", "1.0"]),
            ),
            (
                "filament_ramming_travel_time_nc",
                serde_json::json!(["0.5", "0.9"]),
            ),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "h2c-nc-ram-tt-");
    assert!(case.native.contains("; NOZZLE_CHANGE_END OF"));
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn h2c_type1_nozzle_change_zero_ramming_travel_time_nc_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        H2C_PROJECT,
        &[
            (
                "filament_ramming_volumetric_speed_nc",
                serde_json::json!(["12", "12"]),
            ),
            (
                "filament_ramming_travel_time_nc",
                serde_json::json!(["0", "0"]),
            ),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "h2c-nc-ram-tt-zero-");
    assert!(case.native.contains("; NOZZLE_CHANGE_END OF"));
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}
