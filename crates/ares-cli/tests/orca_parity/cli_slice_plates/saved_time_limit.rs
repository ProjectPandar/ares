use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::super::cli_no_check::run;
use super::{PROJECT, compare, outputs};
use crate::{artifacts, runner::OrcaRunner};

#[test]
fn saved_time_limit_omitted_keeps_all_plate_outputs() {
    verify(&["--slice", "0"], &["plate_1.gcode", "plate_2.gcode"]);
}

#[test]
fn saved_time_limit_omitted_keeps_selected_plate_output() {
    verify(&["--slice", "1"], &["plate_1.gcode"]);
}

#[test]
fn saved_time_limit_before_slice_accepts_all_plates() {
    verify(
        &["--mstpp", "100000", "--slice", "0"],
        &["plate_1.gcode", "plate_2.gcode"],
    );
}

#[test]
fn saved_time_limit_before_slice_accepts_selected_plate() {
    verify(&["--mstpp", "100000", "--slice", "1"], &["plate_1.gcode"]);
}

#[test]
fn saved_time_limit_after_slice_accepts_all_plates() {
    verify(
        &["--slice", "0", "--mstpp", "100000"],
        &["plate_1.gcode", "plate_2.gcode"],
    );
}

#[test]
fn saved_time_limit_after_slice_accepts_selected_plate() {
    verify(&["--slice", "1", "--mstpp", "100000"], &["plate_1.gcode"]);
}

fn verify(flags: &[&str], names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-time-limit-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("project.3mf");
    fs::write(&input, PROJECT).unwrap();
    let mut argv: Vec<OsString> = flags.iter().map(OsString::from).collect();
    argv.extend(["--outputdir".into(), "out".into(), input.into()]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert!(native.stderr.is_empty(), "{root:?}");
    let native_outputs = outputs(&root.join("native/cwd"), true, names);
    let report: Value = serde_json::from_slice(&native_outputs.1).unwrap();
    assert_eq!(report["return_code"], 0, "{root:?}");

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    compare(
        &native_outputs,
        &outputs(&root.join("ares/cwd"), true, names),
        false,
        &root,
    );
}
