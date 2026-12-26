//! Spiral vase closed infill loop orientation in `GCode::extrude_loop`
//! (`GCode.cpp:8528-8536`).

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, golden, runner::stages};

const BASE_SINGLE_BOX: &[u8] =
    include_bytes!("../../../../tests/parity/object-layer-ranges/baseline.3mf");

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

fn check_case(label: &str, patch: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = patch_config(BASE_SINGLE_BOX, |config| {
        let map = config.as_object_mut().unwrap();
        map.insert("spiral_mode".into(), json!("1"));
        map.insert("wall_loops".into(), json!("1"));
        map.insert("top_shell_layers".into(), json!("0"));
        map.insert("sparse_infill_density".into(), json!("0%"));
        map.insert("bottom_shell_layers".into(), json!("3"));
        patch(map);
    });

    let root = tempfile::Builder::new()
        .prefix(&format!("spiral-vase-infill-loop-{label}-"))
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
            ares_core::GenerationMetadata::deterministic(2026, 12, 27, 0, 0, 0),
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
fn spiral_vase_monotonic_corner_loop_ccw() {
    check_case("monotonic-ccw", |map| {
        map.insert("ironing_type".into(), json!("top"));
        map.insert("wall_direction".into(), json!("ccw"));
    });
}

#[test]
fn spiral_vase_concentric_solid_loops_auto() {
    check_case("concentric-auto", |map| {
        map.insert("internal_solid_infill_pattern".into(), json!("concentric"));
        map.insert("bottom_surface_pattern".into(), json!("concentric"));
        map.insert("wall_direction".into(), json!("auto"));
    });
}

#[test]
fn spiral_vase_concentric_solid_loops_cw() {
    check_case("concentric-cw", |map| {
        map.insert("internal_solid_infill_pattern".into(), json!("concentric"));
        map.insert("bottom_surface_pattern".into(), json!("concentric"));
        map.insert("wall_direction".into(), json!("cw"));
    });
}
