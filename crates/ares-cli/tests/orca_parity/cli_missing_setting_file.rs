//! `OrcaSlicer.cpp:2206-2209`: a listed setting file that does not exist exits
//! `CLI_FILE_NOTFOUND` with a complete report (spec:
//! docs/architecture/cli-missing-setting-file.md).

use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn stock(model: &str) -> String {
    path(&format!(
        "tests/parity/adaptive-cubic-bodies/{model}-stock.3mf"
    ))
}

fn compat(name: &str) -> String {
    path(&format!("tests/parity/validation/cli-exit/compat17/{name}"))
}

fn path(relative: &str) -> String {
    repo_root().join(relative).to_str().unwrap().to_owned()
}

/// Runs the same argv in both engines; `@ROOT` in an argument names the case
/// directory, and `missing` is the file Native must report.
fn compare(case: &str, args: &[&str], input: &str, missing: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("missing setting file Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("missing-setting-file-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(
        root.join("malformed.json"),
        "{\n  \"type\": \"filament\",\n",
    )
    .unwrap();
    let root_text = root.to_str().unwrap();
    let missing = missing.replace("@ROOT", root_text);
    let argv: Vec<OsString> = args
        .iter()
        .map(|arg| arg.replace("@ROOT", root_text))
        .chain(["--outputdir", "out", input].map(str::to_owned))
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");

    assert_eq!(native.status.code(), Some(253), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -3, exit...\n",
        "{root:?}"
    );
    assert_eq!(
        native.stderr,
        format!("operator(): can not find setting file: {missing}\n").as_bytes(),
        "{root:?}"
    );
    assert_eq!(
        inventory(&native_cwd),
        ["out/", "out/result.json"],
        "{root:?}"
    );

    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
}

#[test]
fn x1c_project_with_missing_filament_file_reports_file_not_found() {
    compare(
        "x1c-filament",
        &["--slice", "1", "--load-filaments", "missing-filament.json"],
        &stock("x1c"),
        "missing-filament.json",
    );
}

#[test]
fn x1c_project_with_missing_settings_file_reports_file_not_found() {
    compare(
        "x1c-settings",
        &["--slice", "1", "--load-settings", "missing-settings.json"],
        &stock("x1c"),
        "missing-settings.json",
    );
}

#[test]
fn mk4_project_with_missing_filament_file_reports_file_not_found() {
    compare(
        "mk4-filament",
        &["--slice", "1", "--load-filaments", "missing-filament.json"],
        &stock("mk4"),
        "missing-filament.json",
    );
}

#[test]
fn absolute_missing_settings_path_is_reported_as_given() {
    compare(
        "absolute",
        &[
            "--slice",
            "1",
            "--load-settings",
            "@ROOT/absent/missing.json",
        ],
        &stock("x1c"),
        "@ROOT/absent/missing.json",
    );
}

#[test]
fn missing_second_filament_slot_reports_file_not_found() {
    let filaments = format!(
        "{};missing-filament.json",
        compat("filament-generic-pla.json")
    );
    compare(
        "second-slot",
        &["--slice", "1", "--load-filaments", &filaments],
        &stock("x1c"),
        "missing-filament.json",
    );
}

#[test]
fn missing_settings_file_is_reported_before_malformed_filament_file() {
    compare(
        "before-malformed",
        &[
            "--slice",
            "1",
            "--load-settings",
            "missing-settings.json",
            "--load-filaments",
            "@ROOT/malformed.json",
        ],
        &stock("x1c"),
        "missing-settings.json",
    );
}

#[test]
fn stl_with_missing_process_file_reports_file_not_found() {
    let settings = format!("{};missing-process.json", compat("machine-same-name.json"));
    compare(
        "stl",
        &[
            "--slice",
            "1",
            "--load-settings",
            &settings,
            "--load-filaments",
            &compat("filament-generic-pla.json"),
        ],
        &path("tests/parity/stl-exact-repeated-corners/clean.stl"),
        "missing-process.json",
    );
}

#[test]
fn all_plates_slice_with_missing_filament_file_reports_file_not_found() {
    compare(
        "all-plates",
        &["--slice", "0", "--load-filaments", "missing-filament.json"],
        &stock("x1c"),
        "missing-filament.json",
    );
}
