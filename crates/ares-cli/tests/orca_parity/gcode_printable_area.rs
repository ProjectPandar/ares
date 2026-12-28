//! GCodeProcessor.cpp:1866-1999 / GCode.cpp:2166-2173, post-emission rejection.
use std::{
    fs,
    io::{Cursor, Read, Write},
};

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::{Value, json};

#[path = "belt_printable_area.rs"]
mod belt_printable_area;

use crate::runner::{OrcaRunner, stages};

const INPUT: &[u8] = include_bytes!(
    "../../../../.generated-fixtures/tests/parity/validation/timelapse-unprintable-gcode.3mf"
);
const ERROR: &str = "Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer.";

/// `INPUT` on a bed its skirt runs past, with the object still inside the print volume and the
/// tower out of the way: only the emitted path can reach the rejection.
fn skirt_past_the_bed_edge() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(INPUT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["printable_area"] = json!(["0x0", "150x0", "150x150", "0x150"]);
            settings["enable_prime_tower"] = json!("0");
            settings["timelapse_type"] = json!("0");
            settings["skirt_distance"] = json!("40");
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[tokio::test]
async fn skirt_past_the_bed_edge_rejects_after_processing() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = skirt_past_the_bed_edge();
    let directory = tempfile::Builder::new()
        .prefix("gcode-printable-area-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    fs::write(&path, &input).unwrap();
    let output = directory.join("native");
    fs::create_dir(&output).unwrap();
    let failure = stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            output.to_str().unwrap().to_owned(),
            path.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap_err();
    let exit = Some(if cfg!(unix) { 154 } else { -102 });
    assert_eq!(failure.captured.as_ref().unwrap().code, exit);
    let result: Value =
        serde_json::from_slice(&fs::read(output.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["return_code"], -102);
    assert_eq!(result["error_string"], ERROR);
    let retained = fs::read(output.join("plate_1.gcode")).unwrap();

    let overrides = ConfigOverrides::default();
    let bytes = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::default(),
        None,
        &overrides,
        SlicerContext::new(0),
    )
    .await;
    let processed = crate::runner::application::slice_project_plate_processed_validated(
        &input,
        GenerationMetadata::default(),
        None,
        &overrides,
        SlicerContext::new(0),
    )
    .await;
    let Err(byte_error) = bytes else {
        panic!("byte entry accepted");
    };
    let Err(processed_error) = processed else {
        panic!("processed entry accepted");
    };
    for error in [byte_error, processed_error] {
        assert_eq!(error.to_string(), ERROR);
        assert!(
            !matches!(error, SliceError::InvalidInput(_)),
            "must expose a typed processor failure"
        );
    }

    let cli_path = directory.join("ares.gcode");
    let cli = crate::runner::application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(cli.status.code(), exit, "CLI at {directory:?}");
    crate::golden::compare_ordered_bytes_generator_only(&retained, &fs::read(cli_path).unwrap())
        .unwrap_or_else(|error| panic!("retained G-code at {directory:?}: {error}"));
}

/// `OrcaSlicer.cpp:6480-6509` moves a tower stored off the bed before anything is sliced, so the
/// project prints instead of reaching the rejection above.
#[test]
fn off_bed_stored_tower_moves_before_slicing_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let settings = crate::runner::application::settings(INPUT).unwrap();
    let stored: f64 = settings["wipe_tower_y"][0]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let bed_top = settings["printable_area"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let (_, y) = point.as_str().unwrap().split_once('x').unwrap();
            y.parse::<f64>().unwrap()
        })
        .fold(f64::MIN, f64::max);
    assert!(stored >= bed_top, "{stored} is on the {bed_top} mm bed");

    let case =
        crate::runner::native_api_cli::NativeCase::slice(&runner, INPUT, "off-bed-stored-tower-");
    let fitted: f64 = case
        .native
        .lines()
        .find_map(|line| line.strip_prefix("; wipe_tower_y = "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(fitted < bed_top, "Native left the tower at {fitted}");

    let (api, _) = case.compare(GenerationMetadata::default());
    let processed = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(
            crate::runner::application::slice_project_plate_processed_validated(
                INPUT,
                GenerationMetadata::default(),
                None,
                &ConfigOverrides::default(),
                SlicerContext::new(0),
            ),
        )
        .unwrap();
    assert_eq!(processed.gcode, api, "processed entry at {:?}", case.root);
}

#[test]
fn extruder_printable_height_rejects_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project =
        include_bytes!("../../../../tests/parity/printable-height-low/extruder-height.3mf");
    let root = tempfile::Builder::new()
        .prefix("extruder-printable-height-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("input.3mf"), project).unwrap();
    fs::create_dir(root.join("native")).unwrap();
    let native = stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "native".to_owned(),
            "--extruder-printable-height=1,1".to_owned(),
            "input.3mf".to_owned(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err();
    assert_eq!(
        native.captured.as_ref().unwrap().code,
        Some(if cfg!(unix) { 190 } else { -66 })
    );
    let native_result: Value =
        serde_json::from_slice(&fs::read(root.join("native/result.json")).unwrap()).unwrap();
    assert_eq!(native_result["return_code"], -66);
    fs::create_dir(root.join("ares")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .args([
            "--slice",
            "1",
            "--outputdir",
            "ares",
            "--extruder-printable-height=1,1",
            "input.3mf",
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(if cfg!(unix) { 190 } else { -66 })
    );
    let result_path = root.join("ares/result.json");
    let ares_result: Value = serde_json::from_slice(&fs::read(&result_path).unwrap()).unwrap();
    assert_eq!(ares_result["return_code"], native_result["return_code"]);
    assert_eq!(ares_result["error_string"], native_result["error_string"]);
}
