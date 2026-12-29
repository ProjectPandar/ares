//! `OrcaSlicer.cpp:2418-2434,2922-3003,3925-3934`: loaded presets run before
//! the `--info`, `--export-stl`, `--export-3mf` and `--export-settings`
//! actions (spec: docs/architecture/cli-stl-printer-technology.md).

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::{Cursor, Read},
    path::Path,
};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    golden, native_environment,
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

// 2.5.5 OrcaSlicer.cpp:3908-3915 pads filament_colour and :3984-3987 pads
// filament_is_support, so two loaded filament presets no longer raise the
// palette mismatch; every action succeeds like Native.
fn compare_success(case: &str, action: &[&str], presets: &[String]) {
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
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let files = |cwd: &Path| {
        inventory(cwd)
            .into_iter()
            .filter(|name| !name.ends_with('/') && !logs_only_graphics(&cwd.join(name)))
            .collect::<Vec<_>>()
    };
    let native_files = files(&native_cwd);
    assert_eq!(files(&ares_cwd), native_files, "{root:?}");
    for name in native_files {
        let expected = fs::read(native_cwd.join(&name)).unwrap();
        let actual = fs::read(ares_cwd.join(&name)).unwrap();
        if name == "out/result.json" {
            assert_eq!(
                result_comparison_bytes(&actual),
                result_comparison_bytes(&expected),
                "{root:?}"
            );
        } else if name.ends_with(".gcode") {
            golden::compare_ordered_bytes_generator_only(&expected, &actual)
                .unwrap_or_else(|error| panic!("{name}: {error}; {root:?}"));
        } else if name.ends_with(".3mf") {
            assert_eq!(
                zip_members(&actual),
                zip_members(&expected),
                "{name}: {root:?}"
            );
        } else {
            assert_eq!(actual, expected, "{name}: {root:?}");
        }
    }
}

/// Without a display the original logs that it renders no thumbnails.
fn logs_only_graphics(path: &Path) -> bool {
    path.ends_with("00000.log")
        && fs::read_to_string(path).unwrap().lines().all(|line| {
            [
                "error_code 65550",
                "error_code 65542",
                "glfwInit return error",
                "Failed to create GLFW window",
                "OpenGL context unavailable",
            ]
            .iter()
            .any(|graphics| line.contains(graphics))
        })
}

fn zip_members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut members = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        members.insert(file.name().to_owned(), data);
    }
    members
}

const COMPATIBLE_ERROR: &str = "run 3039: process not compatible with printer.";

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
fn two_filament_palette_succeeds_info_like_native() {
    compare_success("twofil-info", &["--info"], &two_filaments());
}

#[test]
fn two_filament_palette_succeeds_export_stl_like_native() {
    compare_success("twofil-export-stl", &["--export-stl"], &two_filaments());
}

#[test]
fn two_filament_palette_succeeds_export_3mf_like_native() {
    compare_success(
        "twofil-export-3mf",
        &["--export-3mf", "re.3mf"],
        &two_filaments(),
    );
}

#[test]
fn two_filament_palette_succeeds_export_settings_like_native() {
    compare_success(
        "twofil-export-settings",
        &["--export-settings", "out/s.json"],
        &two_filaments(),
    );
}

#[test]
fn two_filament_palette_succeeds_arranged_export_stl_like_native() {
    compare_success(
        "twofil-arrange-0-export-stl",
        &["--export-stl", "--arrange", "0"],
        &two_filaments(),
    );
}

#[test]
fn two_filament_palette_logs_on_slice_like_native() {
    compare_success("twofil-slice-1", &["--slice", "1"], &two_filaments());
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
