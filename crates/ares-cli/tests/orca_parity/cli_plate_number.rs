//! `GCode.cpp:4042` + `Print.cpp:5693-5699`: the persistent
//! `plate_number` placeholder is the sliced plate index plus one,
//! left-padded with `'0'` to width two.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner, golden,
    runner::{application::cli_command, stages},
};

fn project(fixture: &[u8], marker: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["layer_change_gcode"] = json!(marker);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check_plate(fixture: &[u8], name: &str, marker: &str, expected_line: &str, plate: Option<u32>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = project(fixture, marker);
    let root: PathBuf = tempfile::Builder::new()
        .prefix(name)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, &project).unwrap();
    let selector = plate.map_or_else(|| "1".to_owned(), |plate| plate.to_string());
    let output_name = format!("plate_{selector}.gcode");
    let native_dir = root.join("native");
    fs::create_dir(&native_dir).unwrap();
    stages::run_live(
        runner.bin(),
        [
            "--slice".to_owned(),
            selector.clone(),
            "--outputdir".to_owned(),
            native_dir.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap();
    let native = fs::read(native_dir.join(&output_name)).unwrap();
    let native_text = String::from_utf8(native.clone()).unwrap();
    assert!(
        native_text.lines().any(|line| line == expected_line),
        "native marker line {expected_line:?} missing"
    );
    let cli_path = root.join("ares.cli.gcode");
    let cli = cli_command()
        .args(["slice", "--plate", selector.as_str(), "-o"])
        .arg(&cli_path)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    let cli_bytes = fs::read(&cli_path).unwrap_or_default();
    let comparison = golden::compare_ordered_bytes_generator_only(&native, &cli_bytes);
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "cli_code": cli.status.code(),
            "cli_comparison": comparison,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(cli.status.success(), "CLI at {root:?}");
    comparison.unwrap_or_else(|error| panic!("CLI at {root:?}: {error}"));
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate_validated(
            &project,
            GenerationMetadata::default(),
            plate,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ));
    let api_bytes = api.unwrap_or_else(|error| panic!("API at {root:?}: {error:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api_bytes)
        .unwrap_or_else(|error| panic!("API at {root:?}: {error}"));
    assert_eq!(api_bytes, cli_bytes, "API/CLI raw equality at {root:?}");
}

const STOCK_FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const TWO_PLATES_FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[test]
fn layer_change_plate_number_is_zero_padded_on_first_plate() {
    check_plate(
        STOCK_FIXTURE,
        "plate-number-first-",
        ";PNX pn=[plate_number]\n",
        ";PNX pn=01",
        None,
    );
}

#[test]
fn layer_change_plate_number_is_zero_padded_on_second_plate() {
    check_plate(
        TWO_PLATES_FIXTURE,
        "plate-number-second-",
        ";PNX pn=[plate_number]\n",
        ";PNX pn=02",
        Some(2),
    );
}

#[test]
fn layer_change_plate_name_control_on_first_plate() {
    check_plate(
        STOCK_FIXTURE,
        "plate-name-control-",
        ";PNX pn=[plate_name]\n",
        ";PNX pn=",
        None,
    );
}

#[test]
fn layer_change_current_filament_id_control_on_first_plate() {
    check_plate(
        STOCK_FIXTURE,
        "plate-current-filament-control-",
        ";PNX fid=[current_filament_id]\n",
        ";PNX fid=0",
        None,
    );
}
