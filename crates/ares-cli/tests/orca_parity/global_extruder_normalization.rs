//! A saved project's global legacy `extruder` of 2 propagates to every
//! feature filament selector still at zero when the print is applied
//! (`PrintConfig.cpp:10350-10374,10428-10452`, called from
//! `PrintApply.cpp:1365` and `OrcaSlicer.cpp:4226`); authored nonzero
//! selectors are kept. The cube therefore prints its walls and infill on
//! the second filament and only its top surface on the first.
//!
//! The input project is saved by the Native CLI at test time and edited in
//! place: one targeted change to `Metadata/project_settings.config`.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use crate::{
    golden,
    runner::{OrcaRunner, application, stages},
};

const CUBE: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const MACHINE_PROCESS: &str = "machine.json;process.json";
const REPEATED_PLA: &str = "pla.json;pla.json";
const PRESETS: &[(&str, &[u8])] = &[
    (
        "machine.json",
        include_bytes!("../../../../tests/parity/bbl-explicit-settings/machine.json"),
    ),
    (
        "process.json",
        include_bytes!("../../../../tests/parity/bbl-explicit-settings/process.json"),
    ),
    (
        "pla.json",
        include_bytes!("../../../../tests/parity/bbl-explicit-settings/pla.json"),
    ),
];

#[test]
fn global_extruder_two_propagates_to_zero_feature_filaments() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("global-extruder-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    export_cube(&root, &runner);
    let input = edit_extruder(&root.join("input.3mf"));
    let native = native_slice(&runner, &root, &input);
    let native_text = std::str::from_utf8(&native).unwrap();
    assert!(
        native_text.lines().any(|line| line.starts_with("T0")),
        "Native target must use T0: {root:?}"
    );
    assert!(
        native_text.lines().any(|line| line.starts_with("T1")),
        "Native target must use T1: {root:?}"
    );
    assert!(
        native_text.contains("; sparse_infill_filament_id = 2"),
        "Native propagation qualification: {root:?}"
    );
    assert!(
        !native_text.contains("\n; extruder = "),
        "Native erased the legacy key: {root:?}"
    );

    let directory = root.join("public");
    fs::create_dir(&directory).unwrap();
    let input_path = directory.join("input.3mf");
    fs::write(&input_path, &input).unwrap();
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(directory.join("cli.gcode"))
        .arg(&input_path)
        .output()
        .unwrap();
    fs::write(directory.join("cli.stdout"), &cli.stdout).unwrap();
    fs::write(directory.join("cli.stderr"), &cli.stderr).unwrap();
    let api = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &input,
            ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ));
    assert!(
        cli.status.success(),
        "target CLI slicing failed: {}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let api = api.unwrap_or_else(|error| panic!("target API slicing failed for {error}; {root:?}"));
    fs::write(directory.join("api.gcode"), &api).unwrap();
    let cli_bytes = fs::read(directory.join("cli.gcode")).unwrap();
    assert_eq!(api, cli_bytes, "raw API/CLI bytes: {root:?}");
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|difference| panic!("strict Native/API: {difference}; {root:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &cli_bytes)
        .unwrap_or_else(|difference| panic!("strict Native/CLI: {difference}; {root:?}"));
    fs::write(
        directory.join("result.json"),
        json!({"case": "extruder-2-of-2", "status": "TARGET_EQUAL"}).to_string(),
    )
    .unwrap();
}

fn export_cube(root: &Path, runner: &OrcaRunner) {
    fs::write(root.join("cube.stl"), CUBE).unwrap();
    for (name, bytes) in PRESETS {
        fs::write(root.join(name), bytes).unwrap();
    }
    stages::run(
        runner.bin(),
        [
            "--export-3mf",
            "input.3mf",
            "--load-settings",
            MACHINE_PROCESS,
            "--load-filaments",
            REPEATED_PLA,
            "cube.stl",
        ]
        .map(str::to_owned),
        stages::Stage::Export,
        root,
    )
    .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}

fn edit_extruder(source: &Path) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(fs::File::open(source).unwrap()).unwrap();
    let mut output = Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(&mut output);
    let mut edited = false;
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in [
                ("extruder", "2"),
                ("sparse_infill_filament_id", "0"),
                ("outer_wall_filament_id", "2"),
                ("inner_wall_filament_id", "0"),
                ("internal_solid_filament_id", "0"),
                ("top_surface_filament_id", "1"),
                ("bottom_surface_filament_id", "0"),
            ] {
                settings[key] = json!(value);
            }
            bytes = serde_json::to_vec(&settings).unwrap();
            edited = true;
        }
        writer
            .start_file(
                entry.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(entry.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
    assert!(edited);
    output.into_inner()
}

fn native_slice(runner: &OrcaRunner, root: &Path, input: &[u8]) -> Vec<u8> {
    let directory = root.join("native");
    fs::create_dir(&directory).unwrap();
    let input_path = directory.join("input.3mf");
    fs::write(&input_path, input).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            directory.to_str().unwrap().to_owned(),
            input_path.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    fs::read(directory.join("plate_1.gcode")).unwrap()
}
