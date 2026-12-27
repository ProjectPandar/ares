#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use serde_json::Value;

use super::cli_no_check::{inventory, run};
use crate::{artifacts, golden, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const K1: &[u8] = include_bytes!("../../../../tests/parity/support-object-skip-flush/k1-saved.3mf");
const COREONE: &[u8] = include_bytes!(
    "../../../../tests/parity/pressure-equalizer-original-feedrate/coreone-plate.3mf"
);
const TWO_BOXES: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-incoming-tool-prime/two-boxes.3mf");

const FAILURE_INVENTORY: &[&str] = &["00000.log", "out/", "out/result.json", "saved.3mf"];
const ADMITTED_INVENTORY: &[&str] = &["out/", "out/plate_1.gcode", "out/result.json", "saved.3mf"];
const FAILURE_STDOUT: &str = "run found error, return -100, exit...\n";
const FAILURE_STDERR: &str = "Unknown label object id!\n";
const FAILURE_LOG: &str = "found slicing or export error for partplate 1\n";
const FAILURE_ERROR: &str = "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.";

const SKIP_FLUSH_OFF: &[&str] = &["--support-object-skip-flush=0"];
const EXCLUDE_OBJECT_OFF: &[&str] = &["--support-object-skip-flush=1", "--exclude-object=0"];
const BY_OBJECT: &[&str] = &[
    "--support-object-skip-flush=1",
    "--print-sequence",
    "by object",
];

#[test]
fn k1_support_object_skip_flush_matches_native_label_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    failure_row(&runner, "k1", K1, &["--support-object-skip-flush=1"]);
}

#[test]
fn coreone_support_object_skip_flush_matches_native_label_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    failure_row(
        &runner,
        "coreone",
        COREONE,
        &["--support-object-skip-flush=1"],
    );
}

#[test]
fn two_boxes_by_object_tool_change_support_object_skip_flush_matches_native_label_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    failure_row(
        &runner,
        "two-boxes-by-object",
        TWO_BOXES,
        &["--support-object-skip-flush=1"],
    );
    admitted_row(
        &runner,
        "two-boxes-skip-flush-off",
        TWO_BOXES,
        SKIP_FLUSH_OFF,
    );
    admitted_row(
        &runner,
        "two-boxes-exclude-object-off",
        TWO_BOXES,
        EXCLUDE_OBJECT_OFF,
    );
}

#[test]
fn k1_support_object_skip_flush_controls_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    control_rows(&runner, "k1", K1);
}

#[test]
fn coreone_support_object_skip_flush_controls_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    control_rows(&runner, "coreone", COREONE);
}

fn control_rows(runner: &OrcaRunner, fixture: &str, input: &[u8]) {
    for (name, options) in [
        ("skip-flush-off", SKIP_FLUSH_OFF),
        ("exclude-object-off", EXCLUDE_OBJECT_OFF),
        ("by-object", BY_OBJECT),
    ] {
        admitted_row(runner, &format!("{fixture}-{name}"), input, options);
    }
}

fn failure_row(runner: &OrcaRunner, fixture: &str, input: &[u8], options: &[&str]) {
    let Row {
        root,
        native_cwd,
        ares_cwd,
        native,
        ares,
    } = run_row(runner, &format!("{fixture}-failure"), input, options);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(native.stdout, FAILURE_STDOUT.as_bytes(), "{root:?}");
    assert_eq!(native.stderr, FAILURE_STDERR.as_bytes(), "{root:?}");
    assert_eq!(inventory(&native_cwd), FAILURE_INVENTORY, "{root:?}");

    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], -100, "{root:?}");
    assert_eq!(report["error_string"], FAILURE_ERROR, "{root:?}");
    assert_eq!(report["plate_index"], 1, "{root:?}");
    assert_eq!(
        fs::read_to_string(native_cwd.join("00000.log")).unwrap(),
        FAILURE_LOG,
        "{root:?}"
    );

    for cwd in [&native_cwd, &ares_cwd] {
        assert_eq!(fs::read(cwd.join("saved.3mf")).unwrap(), input, "{root:?}");
        assert!(!cwd.join("out/plate_1.gcode").exists(), "{root:?}");
        assert_eq!(
            fs::read_to_string(cwd.join("00000.log")).unwrap(),
            FAILURE_LOG,
            "{root:?}"
        );
    }

    assert_eq!(inventory(&ares_cwd), FAILURE_INVENTORY, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
}

fn admitted_row(runner: &OrcaRunner, name: &str, input: &[u8], options: &[&str]) {
    let Row {
        root,
        native_cwd,
        ares_cwd,
        native,
        ares,
    } = run_row(runner, name, input, options);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert!(native.stdout.is_empty(), "{root:?}");
    assert!(native.stderr.is_empty(), "{root:?}");
    assert_eq!(inventory(&native_cwd), ADMITTED_INVENTORY, "{root:?}");
    assert_eq!(inventory(&ares_cwd), ADMITTED_INVENTORY, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    for cwd in [&native_cwd, &ares_cwd] {
        assert_eq!(fs::read(cwd.join("saved.3mf")).unwrap(), input, "{root:?}");
    }

    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    if let Err(difference) =
        golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
    {
        panic!("G-code differs: {difference}: {root:?}");
    }
}

struct Row {
    root: PathBuf,
    native_cwd: PathBuf,
    ares_cwd: PathBuf,
    native: Output,
    ares: Output,
}

fn run_row(runner: &OrcaRunner, name: &str, input: &[u8], options: &[&str]) -> Row {
    let root = tempfile::Builder::new()
        .prefix(&format!("non-bbl-support-object-skip-flush-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv = row_argv(options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(&root, runner.bin(), "native", input, &argv);
    let ares = run_engine(
        &root,
        Path::new(env!("CARGO_BIN_EXE_ares")),
        "ares",
        input,
        &argv,
    );
    Row {
        native_cwd: root.join("native/cwd"),
        ares_cwd: root.join("ares/cwd"),
        root,
        native,
        ares,
    }
}

fn row_argv(options: &[&str]) -> Vec<OsString> {
    let mut argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push("saved.3mf".into());
    argv
}

fn run_engine(root: &Path, bin: &Path, engine: &str, input: &[u8], argv: &[OsString]) -> Output {
    let cwd = root.join("cwd");
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("saved.3mf"), input).unwrap();
    run(bin, root, engine, argv)
}
