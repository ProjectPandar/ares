//! `GCode.cpp:3059-3079`: check on-bed mass after the retained export.
#![cfg(target_os = "linux")]

use super::mass_aware_y_acceleration::a2l_project;
use crate::{
    OrcaRunner, artifacts,
    case_support::{cli_inventory, invoke_cli},
    cli_retained_exit, golden,
    native_wall_clock::result_comparison_bytes,
    runner::{application, native_api_cli::NativeCase, repo_root},
};
use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;
use std::{fs, path::Path};

#[tokio::test]
async fn overweight_plate_rejects_but_retains_the_complete_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = a2l_project(&runner, "a2l-overweight", |settings| {
        settings.insert("machine_max_printed_mass".into(), json!("0.01"));
    });
    let dir = tempfile::Builder::new()
        .prefix("a2l-mass-rejection-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = dir.join("input.3mf");
    fs::write(&input, &project).unwrap();
    cli_retained_exit::run_cli(&input, false, &dir);

    let result = application::slice_project_plate_validated(
        &project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await;
    let Err(SliceError::ToolpathOutsidePrintableArea {
        error_code, gcode, ..
    }) = result
    else {
        panic!("overweight plate must return the typed export error: {dir:?}");
    };
    assert_eq!(u32::from(error_code), 1 << 11);
    fs::write(dir.join("ares.api.gcode"), &gcode).unwrap();
    let native = fs::read(dir.join("native.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &gcode).unwrap();
}

#[test]
fn filament_flushed_off_the_bed_is_not_counted_against_the_limit() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let label = "a2l-off-bed-flush";
    let project = a2l_project(&runner, label, |settings| {
        let purge = "G1 E40 F480\n".repeat(15);
        let end = settings["machine_end_gcode"].as_str().unwrap();
        settings.insert(
            "machine_end_gcode".into(),
            json!(format!(
                "M83\nT0 H-1\n; FLUSH_START\n{purge}; FLUSH_END\n{end}"
            )),
        );
        settings.insert("machine_max_printed_mass".into(), json!("1.5"));
    });
    let native = NativeCase::slice(&runner, &project, &format!("{label}-"));
    assert!(
        native
            .native
            .contains("T0 H-1\n; FLUSH_START\nG1 E40 F480\n")
    );
    let gross_mass: f64 = native
        .native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [g] = "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(gross_mass > 1.5, "gross mass must exceed the threshold");
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

const PARENT_WARNING: &str = "[WARNING]: the parent path out is not there, create it!\n";
const PRINTED_MASS_LOG: &str = "plate 1: found gcode in unprintable area of multi extruder printers! gcode_result->gcode_check_result.error_code = 2048\n";
const PRINTABLE_AREA_LOG: &str = "plate 1: found gcode in unprintable area of the printers! gcode_result->gcode_check_result.error_code = 4\n";
const REPORT_MESSAGE: &str = "Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer.";

#[derive(Clone, Copy)]
enum RetainedInput {
    SavedPrintedMass,
    SavedPrintableArea,
    DirectStlPrintedMass,
}

#[derive(Clone, Copy)]
enum OutputDestination {
    Absent,
    Existing,
    Omitted,
}

#[test]
fn saved_printed_mass_retained_failure_absent_output() {
    retained_failure(RetainedInput::SavedPrintedMass, false);
}

#[test]
fn saved_printed_mass_retained_failure_existing_output() {
    retained_failure(RetainedInput::SavedPrintedMass, true);
}

#[test]
fn saved_printable_area_retained_failure_absent_output() {
    retained_failure(RetainedInput::SavedPrintableArea, false);
}

#[test]
fn saved_printable_area_retained_failure_existing_output() {
    retained_failure(RetainedInput::SavedPrintableArea, true);
}

#[test]
fn direct_stl_printed_mass_retained_failure_absent_output() {
    retained_failure(RetainedInput::DirectStlPrintedMass, false);
}

#[test]
fn direct_stl_printed_mass_retained_failure_existing_output() {
    retained_failure(RetainedInput::DirectStlPrintedMass, true);
}

#[test]
fn saved_printed_mass_retained_failure_no_outputdir() {
    retained_failure_without_outputdir(RetainedInput::SavedPrintedMass);
}

#[test]
fn saved_printable_area_retained_failure_no_outputdir() {
    retained_failure_without_outputdir(RetainedInput::SavedPrintableArea);
}

#[test]
fn direct_stl_printed_mass_retained_failure_no_outputdir() {
    retained_failure_without_outputdir(RetainedInput::DirectStlPrintedMass);
}

#[test]
fn combined_printed_mass_retained_failure_absent_output() {
    combined_retained_failure(OutputDestination::Absent);
}

#[test]
fn combined_printed_mass_retained_failure_existing_output() {
    combined_retained_failure(OutputDestination::Existing);
}

#[test]
fn combined_printed_mass_retained_failure_no_outputdir() {
    combined_retained_failure(OutputDestination::Omitted);
}

fn retained_failure(input: RetainedInput, existing: bool) {
    run_retained_failure(
        input,
        if existing {
            OutputDestination::Existing
        } else {
            OutputDestination::Absent
        },
        false,
    );
}

fn retained_failure_without_outputdir(input: RetainedInput) {
    run_retained_failure(input, OutputDestination::Omitted, false);
}

fn combined_retained_failure(destination: OutputDestination) {
    run_retained_failure(RetainedInput::SavedPrintedMass, destination, true);
}

fn run_retained_failure(input: RetainedInput, destination: OutputDestination, archive: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("printed-mass-retained-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    fs::create_dir_all(&native_cwd).unwrap();
    fs::create_dir_all(&ares_cwd).unwrap();
    let existing = matches!(destination, OutputDestination::Existing);
    let omitted = matches!(destination, OutputDestination::Omitted);
    if existing {
        fs::create_dir(native_cwd.join("out")).unwrap();
        fs::create_dir(ares_cwd.join("out")).unwrap();
    }
    let warning = if matches!(destination, OutputDestination::Absent) {
        PARENT_WARNING
    } else {
        ""
    };
    let (mut argv, input_name, expected_log) = match input {
        RetainedInput::SavedPrintedMass => {
            let saved = resave_native(
                runner.bin(),
                &root,
                &repo_root().join("tests/parity/adaptive-cubic-bodies/mk4-stock.3mf"),
            );
            for cwd in [&native_cwd, &ares_cwd] {
                fs::write(cwd.join("input.3mf"), &saved).unwrap();
            }
            (
                vec!["--slice", "1", "--machine-max-printed-mass", "0.5"],
                "input.3mf",
                format!("{warning}{PRINTED_MASS_LOG}"),
            )
        }
        RetainedInput::SavedPrintableArea => {
            let saved = resave_native(
                runner.bin(),
                &root,
                &repo_root().join(
                    ".generated-fixtures/tests/parity/validation/print-volume-stock-circle-inward.3mf",
                ),
            );
            for cwd in [&native_cwd, &ares_cwd] {
                fs::write(cwd.join("input.3mf"), &saved).unwrap();
            }
            (
                vec!["--slice", "1"],
                "input.3mf",
                format!("{warning}{PRINTABLE_AREA_LOG}"),
            )
        }
        RetainedInput::DirectStlPrintedMass => {
            let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
            for name in [
                "machine.json",
                "process.json",
                "filament.json",
                "cube10.stl",
            ] {
                for cwd in [&native_cwd, &ares_cwd] {
                    fs::copy(fixture.join(name), cwd.join(name)).unwrap();
                }
            }
            (
                vec![
                    "--slice",
                    "0",
                    "--arrange",
                    "0",
                    "--load-settings",
                    "machine.json;process.json",
                    "--load-filaments",
                    "filament.json",
                    "--machine-max-printed-mass",
                    "0.5",
                ],
                "cube10.stl",
                format!("{warning}{PRINTED_MASS_LOG}"),
            )
        }
    };
    if !omitted {
        argv.extend(["--outputdir", "out"]);
    }
    if archive {
        argv.extend(["--export-3mf", "out.3mf"]);
    }
    argv.push(input_name);
    for (cwd, bin) in [
        (&native_cwd, runner.bin().as_path()),
        (&ares_cwd, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        assert_eq!(invoke_cli(bin, cwd, &argv), Some(154), "{root:?} {cwd:?}");
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("ares").join(channel)).unwrap(),
            fs::read(root.join("native").join(channel)).unwrap(),
            "{root:?} {channel}"
        );
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "{root:?}"
    );
    for cwd in [&native_cwd, &ares_cwd] {
        let path = cwd.join("00000.log");
        assert_eq!(
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
            expected_log,
            "{root:?}"
        );
    }
    let report_path = if omitted {
        "result.json"
    } else {
        "out/result.json"
    };
    let native_report = fs::read(native_cwd.join(report_path)).unwrap();
    let ares_report = fs::read(ares_cwd.join(report_path)).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{root:?}"
    );
    let report: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], -102, "{root:?}");
    assert_eq!(report["error_string"], REPORT_MESSAGE, "{root:?}");
    if omitted {
        for cwd in [&native_cwd, &ares_cwd] {
            assert!(!cwd.join("plate_1.gcode").exists(), "{root:?}");
        }
    } else {
        let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
        assert!(!native_gcode.is_empty(), "{root:?}");
        golden::compare_ordered_bytes_generator_only(
            &native_gcode,
            &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    }
    if archive {
        let archive = if omitted { "out.3mf" } else { "out/out.3mf" };
        for cwd in [&native_cwd, &ares_cwd] {
            assert!(!cwd.join(archive).exists(), "{root:?}");
        }
    }
}

fn resave_native(bin: &Path, root: &Path, source: &Path) -> Vec<u8> {
    let cwd = root.join("save/cwd");
    fs::create_dir_all(&cwd).unwrap();
    assert_eq!(
        invoke_cli(
            bin,
            &cwd,
            &["--export-3mf", "saved.3mf", source.to_str().unwrap()]
        ),
        Some(0),
        "{root:?}"
    );
    fs::read(cwd.join("saved.3mf")).unwrap()
}
