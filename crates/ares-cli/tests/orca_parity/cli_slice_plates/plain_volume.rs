use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{OrcaRunner, compare, outputs, plain_slice::plain_3mf};
use crate::{artifacts, load_settings_3mf::load_settings_3mf_fixture};

#[test]
fn tall_tower_reports_unrotated_arrangement() {
    check(Tower, "0", &[], Hint);
}

#[test]
fn tall_tower_reports_forced_arrangement() {
    check(Tower, "0", &["--arrange", "1"], Hint);
}

#[test]
fn tall_tower_reports_unrotated_arrangement_on_slice_one() {
    check(Tower, "1", &[], Hint);
}

#[test]
fn tall_tower_with_rotations_omits_hint() {
    check(Tower, "0", &["--allow-rotations"], Empty);
}

#[test]
fn tall_tower_without_arrangement_omits_hint() {
    check(Tower, "0", &["--arrange", "0"], Empty);
}

#[test]
fn offset_cube_is_arranged_before_printer_validation() {
    check(OffsetCube, "0", &[], InvalidPrinter);
}

#[test]
fn offset_cube_remains_outside_without_arrangement() {
    check(OffsetCube, "0", &["--arrange", "0"], Empty);
}

#[test]
fn tall_tower_with_loaded_presets_reports_unrotated_arrangement() {
    check(LoadedTower, "0", &[], Hint);
}

#[test]
fn tall_tower_with_loaded_presets_and_rotations_omits_hint() {
    check(LoadedTower, "0", &["--allow-rotations"], Empty);
}

#[test]
fn tall_tower_with_loaded_presets_without_arrangement_omits_hint() {
    check(LoadedTower, "0", &["--arrange", "0"], Empty);
}

enum Model {
    Tower,
    LoadedTower,
    OffsetCube,
}
use Model::*;

enum Reason {
    Hint,
    Empty,
    InvalidPrinter,
}
use Reason::*;

fn check(model: Model, selection: &str, extra: &[&str], reason: Reason) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("plain-volume-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (height, x) = match model {
        Tower => (120, 0),
        LoadedTower => (300, 0),
        OffsetCube => (10, 300),
    };
    let input = root.join("plain.3mf");
    let bytes = plain_3mf(&[(1, "box", (10, 10, height), (x, 0, 0))], &[(1, None)]);
    fs::write(&input, bytes).unwrap();
    let mut args: Vec<OsString> = ["--slice", selection, "--outputdir", "out"]
        .into_iter()
        .chain(extra.iter().copied())
        .map(OsString::from)
        .collect();
    if matches!(model, LoadedTower) {
        let machine = load_settings_3mf_fixture("machine.json");
        let process = load_settings_3mf_fixture("process.json");
        args.extend([
            "--load-settings".into(),
            format!("{};{}", machine.display(), process.display()).into(),
            "--load-filaments".into(),
            load_settings_3mf_fixture("compatible-filament-0.json").into_os_string(),
        ]);
    }
    args.push(input.into_os_string());
    let native = run(runner.bin(), &root, "native", &args);
    let expected = outputs(&root.join("native/cwd"), true, &[]);
    let report: serde_json::Value = serde_json::from_slice(&expected.1).unwrap();
    let code = if matches!(reason, InvalidPrinter) {
        -51
    } else {
        -50
    };
    assert_eq!(report["return_code"], code, "{root:?}");
    assert_eq!(native.status.code(), Some(256 + code), "{root:?}");
    assert_eq!(report["plate_index"], 1, "{root:?}");
    match reason {
        Hint => assert!(String::from_utf8_lossy(&native.stderr).contains("--allow-rotations")),
        Empty => assert!(native.stderr.is_empty(), "{root:?}"),
        InvalidPrinter => assert!(String::from_utf8_lossy(&native.stderr).contains("G92 E0")),
    }

    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(actual.status.code(), native.status.code(), "{root:?}");
    assert_eq!(actual.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd/out")),
        inventory(&root.join("native/cwd/out")),
        "{root:?}"
    );
    let result = outputs(&root.join("ares/cwd"), true, &[]);
    compare(&expected, &result, false, &root);
}
