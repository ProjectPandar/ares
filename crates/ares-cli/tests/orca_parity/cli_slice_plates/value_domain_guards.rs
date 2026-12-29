use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::super::cli_no_check::{inventory, run};
use super::override_diagnostics::run_engine;
use super::{compare, outputs};
use crate::runner::{OrcaRunner, repo_root};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const AREA: &str = "--printable-area";
const SKIRT: &str = "--skirt-height";

// v2.5.5 builds plates from the override at OrcaSlicer.cpp:4402-4507 without
// the old CLI refusal, so these one/two-point areas slice normally.
#[test]
fn single_point_printable_area_matches_native_nothing_to_slice() {
    verify_slice(AREA, "0x0", "printable-area-single-point");
}

#[test]
fn two_point_printable_area_matches_native_nothing_to_slice() {
    verify_slice(AREA, "0x0,10x0", "printable-area-two-point");
}

#[test]
fn small_rectangle_printable_area_matches_native_nothing_to_slice() {
    verify_failure(
        AREA,
        "0x0,10x0,10x10,0x10",
        206,
        "printable-area-small-rectangle",
    );
}

#[test]
fn negative_coordinate_printable_area_matches_native_nothing_to_slice() {
    verify_slice(AREA, "-5x-5,0x0", "printable-area-negative-coords");
}

#[test]
fn three_point_printable_area_matches_native() {
    verify_failure(
        AREA,
        "-100x-100,400x-100,-100x400",
        206,
        "printable-area-three-point",
    );
}

#[test]
fn negative_skirt_height_matches_native_cli_validation() {
    verify_failure(SKIRT, "-1", 254, "skirt-height-negative");
}

#[test]
fn skirt_height_above_maximum_matches_native_cli_validation() {
    verify_failure(SKIRT, "10001", 254, "skirt-height-above-maximum");
}

#[test]
fn positive_skirt_height_matches_native_slice() {
    verify_slice(SKIRT, "2", "skirt-height-positive");
}

fn prepare(
    runner: &OrcaRunner,
    label: &str,
    option: &str,
    value: &str,
) -> (PathBuf, Vec<OsString>) {
    let root = runner.work_dir().join(label);
    let saved = root.join("saved.3mf");
    let export = [
        OsString::from("--export-3mf"),
        saved.clone().into_os_string(),
        repo_root().join(MK4).into_os_string(),
    ];
    let result = run(runner.bin(), &root, "resave", &export);
    assert!(result.status.success(), "{root:?}: {result:?}");
    let mut argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out", option, value]
        .into_iter()
        .map(OsString::from)
        .collect();
    argv.push(saved.into_os_string());
    (root, argv)
}

fn verify_failure(option: &str, value: &str, expected_exit: i32, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, argv) = prepare(&runner, label, option, value);
    let native = run_engine(runner.bin(), &root, "native", &argv, false);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        false,
    );
    assert_eq!(native.status.code(), Some(expected_exit), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let expected = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let files = inventory(&expected);
    assert_eq!(inventory(&actual), files, "{root:?}");
    if expected_exit == 206 {
        assert_eq!(files, vec!["00000.log".to_owned()], "{root:?}");
    } else {
        assert!(files.is_empty(), "{root:?}");
    }
    for path in files.iter().filter(|name| name.ends_with(".log")) {
        assert_eq!(
            fs::read_to_string(actual.join(path)).unwrap(),
            fs::read_to_string(expected.join(path)).unwrap(),
            "{path} in {root:?}"
        );
    }
}

fn verify_slice(option: &str, value: &str, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, argv) = prepare(&runner, label, option, value);
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert!(native.status.success(), "{root:?}: {native:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let expected = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let files = inventory(&expected);
    assert_eq!(inventory(&actual), files, "{root:?}");
    for path in files.iter().filter(|name| name.ends_with(".log")) {
        assert_eq!(
            fs::read_to_string(actual.join(path)).unwrap(),
            fs::read_to_string(expected.join(path)).unwrap(),
            "{path} in {root:?}"
        );
    }
    compare(
        &outputs(&expected, true, &["plate_1.gcode"]),
        &outputs(&actual, true, &["plate_1.gcode"]),
        false,
        &root,
    );
}
