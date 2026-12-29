//! `OrcaSlicer.cpp:2418-2434,2922-3003,3925-3934`: loaded presets run before
//! the `--info`, `--export-stl`, `--export-3mf` and `--export-settings`
//! actions (spec: docs/architecture/cli-stl-printer-technology.md).

use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn compat(name: &str) -> String {
    path(&format!("tests/parity/validation/cli-exit/compat17/{name}"))
}

fn path(relative: &str) -> String {
    repo_root().join(relative).to_str().unwrap().to_owned()
}

fn presets(process: &str, filaments: &[String]) -> Vec<String> {
    let settings = format!(
        "{};{}",
        compat("machine-same-name.json"),
        compat(&format!("process-compatible-{process}.json"))
    );
    vec![
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filaments.join(";"),
    ]
}

fn incompatible_process() -> Vec<String> {
    presets("excluding", &[compat("filament-generic-pla.json")])
}

fn two_filaments() -> Vec<String> {
    let filament = compat("filament-generic-pla.json");
    presets("including", &[filament.clone(), filament])
}

/// Runs the action with `clean.stl` in both engines and expects Native's exit `code`. The
/// complete Native error log line must be reproduced by Ares, along with stdout, stderr,
/// inventory and `result.json`.
fn compare(case: &str, action: &[&str], presets: &[String], code: i32, log_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("STL preset stages Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("stl-preset-stages-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = path("tests/parity/stl-exact-repeated-corners/clean.stl");
    let argv: Vec<OsString> = action
        .iter()
        .map(|arg| (*arg).to_owned())
        .chain(presets.iter().cloned())
        .chain(["--outputdir".to_owned(), "out".to_owned(), input])
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");

    assert_eq!(native.status.code(), Some(code), "{root:?}");
    let expected_log = format!("{log_line}\n");
    let native_log = fs::read(native_cwd.join("00000.log")).unwrap();
    assert_eq!(native_log, expected_log.as_bytes(), "{root:?}");
    assert_eq!(
        inventory(&native_cwd),
        ["00000.log", "out/", "out/result.json"],
        "{root:?}"
    );
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).unwrap(),
        native_log,
        "{root:?}"
    );
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
}

const COMPATIBLE_ERROR: &str = "run 3001: process not compatible with printer.";
const PALETTE_ERROR: &str = "filament_is_support's count 1 not equal to filament_colour's size 2";

#[test]
fn incompatible_process_fails_info_like_native() {
    compare(
        "incompat-info",
        &["--info"],
        &incompatible_process(),
        239,
        COMPATIBLE_ERROR,
    );
}

#[test]
fn incompatible_process_fails_export_stl_like_native() {
    compare(
        "incompat-export-stl",
        &["--export-stl"],
        &incompatible_process(),
        239,
        COMPATIBLE_ERROR,
    );
}

#[test]
fn incompatible_process_fails_export_3mf_like_native() {
    compare(
        "incompat-export-3mf",
        &["--export-3mf", "re.3mf"],
        &incompatible_process(),
        239,
        COMPATIBLE_ERROR,
    );
}

#[test]
fn incompatible_process_fails_export_settings_like_native() {
    compare(
        "incompat-export-settings",
        &["--export-settings", "s.json"],
        &incompatible_process(),
        239,
        COMPATIBLE_ERROR,
    );
}

#[test]
fn incompatible_process_fails_arranged_export_stl_like_native() {
    compare(
        "incompat-arrange-0-export-stl",
        &["--export-stl", "--arrange", "0"],
        &incompatible_process(),
        239,
        COMPATIBLE_ERROR,
    );
}

#[test]
fn two_filament_palette_fails_info_like_native() {
    compare(
        "twofil-info",
        &["--info"],
        &two_filaments(),
        251,
        PALETTE_ERROR,
    );
}

#[test]
fn two_filament_palette_fails_export_stl_like_native() {
    compare(
        "twofil-export-stl",
        &["--export-stl"],
        &two_filaments(),
        251,
        PALETTE_ERROR,
    );
}

#[test]
fn two_filament_palette_fails_export_3mf_like_native() {
    // OrcaSlicer.cpp:3983-3985 grows filament_is_support to the palette, so
    // 2.5.5 no longer fails this export with the old count mismatch.
    compare_success(
        "twofil-export-3mf",
        &["--export-3mf", "re.3mf"],
        &two_filaments(),
        "re.3mf",
    );
}

#[test]
fn two_filament_palette_fails_export_settings_like_native() {
    compare_success(
        "twofil-export-settings",
        &["--export-settings", "out/s.json"],
        &two_filaments(),
        "s.json",
    );
}

fn compare_success(case: &str, action: &[&str], presets: &[String], exported: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("stl-preset-stages-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = path("tests/parity/stl-exact-repeated-corners/clean.stl");
    let argv: Vec<OsString> = action
        .iter()
        .map(|arg| (*arg).to_owned())
        .chain(presets.iter().cloned())
        .chain(["--outputdir".to_owned(), "out".to_owned(), input])
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let mut native_files = inventory(&native_cwd);
    native_files.retain(|file| file.as_str() != "00000.log");
    let mut ares_files = inventory(&ares_cwd);
    ares_files.retain(|file| file.as_str() != "00000.log");
    assert_eq!(ares_files, native_files, "{root:?}");
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
    let native_export = native_cwd.join("out").join(exported);
    let ares_export = ares_cwd.join("out").join(exported);
    if exported.ends_with(".3mf") {
        let members = |path: &Path| {
            let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
            (0..archive.len())
                .map(|index| {
                    let mut entry = archive.by_index(index).unwrap();
                    let mut bytes = Vec::new();
                    std::io::Read::read_to_end(&mut entry, &mut bytes).unwrap();
                    (entry.name().to_owned(), bytes)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(members(&ares_export), members(&native_export), "{root:?}");
    } else {
        assert_eq!(
            fs::read(&ares_export).unwrap(),
            fs::read(&native_export).unwrap(),
            "{root:?}"
        );
    }
}

#[test]
fn two_filament_palette_fails_arranged_export_stl_like_native() {
    compare(
        "twofil-arrange-0-export-stl",
        &["--export-stl", "--arrange", "0"],
        &two_filaments(),
        251,
        PALETTE_ERROR,
    );
}

#[test]
fn two_filament_palette_logs_on_slice_like_native() {
    compare(
        "twofil-slice-1",
        &["--slice", "1"],
        &two_filaments(),
        251,
        PALETTE_ERROR,
    );
}

#[test]
fn non_filament_preset_in_filament_list_fails_info_like_native() {
    let filenames = vec![compat("machine-same-name.json")];
    let presets = presets("including", &filenames);
    let log = format!(
        "run: unknown config type machine of file {} in load-filaments",
        filenames[0]
    );
    compare("non-filament-info", &["--info"], &presets, 251, &log);
}
