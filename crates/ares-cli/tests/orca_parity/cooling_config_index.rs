//! Per-variant `CoolingBuffer` config index lookup (`CoolingBuffer.cpp:766-772, 808`,
//! `GCode.cpp:5077-5081`, `Print.cpp:5074-5153`).

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, golden, runner::stages};

#[path = "cooling_config_index/cooling_fan_speed.rs"]
mod cooling_fan_speed;

const BASE_TWO_FILAMENT: &[u8] =
    include_bytes!("../../../../tests/parity/startup-fan-initial-tool/aux-on-both-open.3mf");

fn patch_config(input: &[u8], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut change = Some(change);
    let mut patched = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            (change.take().unwrap())(&mut config);
            bytes = serde_json::to_vec(&config).unwrap();
            patched = true;
        }
        output
            .start_file(
                name,
                SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert!(patched, "Metadata/project_settings.config not found");
    output.finish().unwrap().into_inner()
}

fn check_case(label: &str, auxiliary_fan: &str, self_index: Option<&[&str]>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = patch_config(BASE_TWO_FILAMENT, |config| {
        let map = config.as_object_mut().unwrap();
        map.insert("fan_min_speed".into(), json!(["20", "85"]));
        map.insert("fan_max_speed".into(), json!(["40", "100"]));
        map.insert("additional_cooling_fan_speed".into(), json!(["10", "70"]));
        map.insert("auxiliary_fan".into(), json!(auxiliary_fan));
        map.insert("slow_down_layer_time".into(), json!(["100", "100"]));
        map.insert("fan_cooling_layer_time".into(), json!(["120", "120"]));
        map.insert("close_fan_the_first_x_layers".into(), json!(["0", "0"]));
        match self_index {
            Some(values) => {
                map.insert("filament_self_index".into(), json!(values));
            }
            None => {
                map.remove("filament_self_index");
            }
        }
    });

    let root = tempfile::Builder::new()
        .prefix(&format!("cooling-config-index-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let directory = root.join("case");
    let native_dir = directory.join("native");
    fs::create_dir_all(&native_dir).unwrap();
    let input_path = directory.join("input.3mf");
    fs::write(&input_path, &input).unwrap();

    stages::run(
        runner.bin(),
        vec![
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            native_dir.to_str().unwrap().into(),
            input_path.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let result: Value =
        serde_json::from_slice(&fs::read(native_dir.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["return_code"], 0, "Native {label} failed: {result}");
    let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let api = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            &input,
            ares_core::GenerationMetadata::deterministic(2026, 12, 26, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("Ares API {label}: {error:?}"));
    let cli_path = directory.join("ares.cli.gcode");
    let cli = crate::runner::application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(&input_path)
        .output()
        .unwrap();
    assert!(cli.status.success(), "Ares CLI {label}: {cli:?}");
    let cli_bytes = fs::read(&cli_path).unwrap();

    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("Ares API strict {label}: {error}"));
    golden::compare_ordered_bytes_generator_only(&native, &cli_bytes)
        .unwrap_or_else(|error| panic!("Ares CLI strict {label}: {error}"));
    assert_eq!(api, cli_bytes, "Ares API/CLI mismatch {label}");
}

#[test]
fn cooling_config_index_absent_self_index_no_aux() {
    check_case("absent-no-aux", "0", None);
}

#[test]
fn cooling_config_index_reordered_self_index() {
    check_case("reordered-2-1", "1", Some(&["2", "1"]));
}

#[test]
fn cooling_config_index_repeated_self_index() {
    check_case("repeated-1-1", "1", Some(&["1", "1"]));
}

#[test]
fn cooling_config_index_zero_clamped_self_index() {
    check_case("zero-clamped-2-0", "1", Some(&["2", "0"]));
}

#[test]
fn cooling_config_index_sequential_control() {
    check_case("sequential-1-2", "1", Some(&["1", "2"]));
}
