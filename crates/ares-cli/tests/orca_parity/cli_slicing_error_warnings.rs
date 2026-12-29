#![cfg(target_os = "linux")]
//! `OrcaSlicer.cpp:7142-7178`: slicing warnings are drained into `result.json`
//! only after `Print::process()` returns.

use std::{ffi::OsString, fs};

use serde_json::Value;

use super::cli_no_check::{inventory, run};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const PRIME_TOWER: &[u8] =
    include_bytes!("../../../../tests/parity/prime-tower-warning/two-extruder.3mf");
const CUSTOM_GCODE: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/cli-exit/custom-gcode/mk4-interpolate-table-range.3mf"
);

#[test]
fn process_error_leaves_slicing_warnings_empty_like_native() {
    compare(
        "prime-tower-outside",
        PRIME_TOWER,
        &["--arrange", "1", "--slice", "0"],
        (0, 0, true),
    );
}

#[test]
fn export_error_keeps_slicing_warnings_like_native() {
    compare(
        "custom-gcode-export",
        CUSTOM_GCODE,
        &["--arrange", "1", "--slice", "0"],
        (156, -100, true),
    );
}

fn compare(
    label: &str,
    input: &[u8],
    actions: &[&str],
    (exit, return_code, expect_warnings): (i32, i32, bool),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-slicing-error-warnings-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("input.3mf");
    fs::write(&project, input).unwrap();
    let argv: Vec<OsString> = ["--debug", "2", "--outputdir", "out"]
        .into_iter()
        .chain(actions.iter().copied())
        .chain([project.to_str().unwrap()])
        .map(OsString::from)
        .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
    );
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(native.status.code(), Some(exit), "{root:?}");
    assert_eq!(report["return_code"], return_code, "{root:?}");
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(!warnings.is_empty(), expect_warnings, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "complete result.json differs: {root:?}\nares={}",
        String::from_utf8_lossy(&ares_report)
    );
}
