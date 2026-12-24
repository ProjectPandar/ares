//! `OrcaSlicer.cpp:2216-2220` and `Config.cpp:1161-1164`: a listed setting file that is not
//! valid JSON exits `CLI_CONFIG_FILE_ERROR` with two log records (spec:
//! docs/architecture/cli-malformed-setting-file.md).

use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[path = "cli_malformed_setting_file/thumbnails.rs"]
mod thumbnails;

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

/// A real compat17 preset cut after its first `lines` lines, each ending a member with `,`.
fn truncated(root: &Path, name: &str, source: &str, lines: usize) {
    let text = fs::read_to_string(compat(source)).unwrap();
    let kept: String = text.split_inclusive('\n').take(lines).collect();
    assert!(kept.ends_with(",\n"), "{source} line {lines}");
    fs::write(root.join(name), kept).unwrap();
}

/// Runs the same argv in both engines from `root/cwd`; `@ROOT` in an argument names the
/// case directory, and `file` is the malformed file Native must report. With `log` false
/// (`--debug 0`), neither engine writes a log.
fn compare(case: &str, args: &[&str], input: &str, (file, log): (&str, bool)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("malformed setting file Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("malformed-setting-file-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    truncated(
        &root,
        "truncated-filament.json",
        "filament-generic-pla.json",
        4,
    );
    truncated(
        &root,
        "truncated-process.json",
        "process-compatible-excluding.json",
        9,
    );
    let root_text = root.to_str().unwrap();
    let file = file.replace("@ROOT", root_text);
    let argv: Vec<OsString> = args
        .iter()
        .map(|arg| arg.replace("@ROOT", root_text))
        .chain(["--outputdir", "out", input].map(str::to_owned))
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    compare_invalid_preset(&root, runner.bin(), &argv);
    let native_cwd = root.join("native/cwd");
    let native_inventory = inventory(&native_cwd);
    if log {
        assert_eq!(
            native_inventory,
            ["00000.log", "out/", "out/result.json"],
            "{root:?}"
        );
        let text = fs::read_to_string(native_cwd.join("00000.log")).unwrap();
        let parse = format!(
            "load_from_json: parse {file} got a nlohmann::detail::parse_error, reason = \
             [json.exception.parse_error.101] parse error at line "
        );
        let record = format!("operator():Can not load config from file {file}\n");
        assert!(text.contains(&parse) && text.ends_with(&record), "{root:?}");
    } else {
        assert_eq!(native_inventory, ["out/", "out/result.json"], "{root:?}");
    }
}

/// Both engines refuse `argv` with `CLI_CONFIG_FILE_ERROR` and leave the same output, files and log.
fn compare_invalid_preset(root: &Path, native_bin: &Path, argv: &[OsString]) {
    let native = run(native_bin, root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");

    assert_eq!(native.status.code(), Some(251), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -5, exit...\n",
        "{root:?}"
    );
    assert_eq!(native.stderr, b"", "{root:?}");

    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "{root:?}"
    );
}

#[test]
fn x1c_project_with_truncated_filament_file_reports_invalid_preset() {
    compare(
        "x1c-filament",
        &[
            "--slice",
            "1",
            "--load-filaments",
            "../truncated-filament.json",
        ],
        &stock("x1c"),
        ("../truncated-filament.json", true),
    );
}

#[test]
fn x1c_project_with_truncated_process_file_reports_invalid_preset() {
    compare(
        "x1c-process",
        &[
            "--slice",
            "1",
            "--load-settings",
            "@ROOT/truncated-process.json",
        ],
        &stock("x1c"),
        ("@ROOT/truncated-process.json", true),
    );
}

#[test]
fn mk4_project_with_truncated_filament_file_reports_invalid_preset() {
    compare(
        "mk4-filament",
        &[
            "--slice",
            "1",
            "--load-filaments",
            "@ROOT/truncated-filament.json",
        ],
        &stock("mk4"),
        ("@ROOT/truncated-filament.json", true),
    );
}

#[test]
fn truncated_settings_file_is_reported_before_missing_filament_file() {
    compare(
        "before-missing-filament",
        &[
            "--slice",
            "1",
            "--load-settings",
            "@ROOT/truncated-process.json",
            "--load-filaments",
            "missing-filament.json",
        ],
        &stock("x1c"),
        ("@ROOT/truncated-process.json", true),
    );
}

#[test]
fn truncated_settings_file_is_reported_before_later_missing_settings_file() {
    compare(
        "before-missing-settings",
        &[
            "--slice",
            "1",
            "--load-settings",
            "@ROOT/truncated-process.json;missing-settings.json",
        ],
        &stock("x1c"),
        ("@ROOT/truncated-process.json", true),
    );
}

#[test]
fn truncated_second_filament_slot_reports_invalid_preset() {
    let filaments = format!(
        "{};@ROOT/truncated-filament.json",
        compat("filament-generic-pla.json")
    );
    compare(
        "second-slot",
        &["--slice", "1", "--load-filaments", &filaments],
        &stock("x1c"),
        ("@ROOT/truncated-filament.json", true),
    );
}

#[test]
fn stl_with_truncated_process_file_reports_invalid_preset() {
    let settings = format!(
        "{};@ROOT/truncated-process.json",
        compat("machine-same-name.json")
    );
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
        ("@ROOT/truncated-process.json", true),
    );
}

#[test]
fn export_3mf_with_truncated_filament_file_reports_invalid_preset() {
    compare(
        "export-3mf",
        &[
            "--export-3mf",
            "re.3mf",
            "--load-filaments",
            "@ROOT/truncated-filament.json",
        ],
        &stock("x1c"),
        ("@ROOT/truncated-filament.json", true),
    );
}

#[test]
fn all_plates_slice_with_truncated_filament_file_reports_invalid_preset() {
    compare(
        "all-plates",
        &[
            "--slice",
            "0",
            "--load-filaments",
            "@ROOT/truncated-filament.json",
        ],
        &stock("x1c"),
        ("@ROOT/truncated-filament.json", true),
    );
}

#[test]
fn debug_level_zero_reports_truncated_file_without_log() {
    compare(
        "debug-zero",
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--load-filaments",
            "@ROOT/truncated-filament.json",
        ],
        &stock("x1c"),
        ("@ROOT/truncated-filament.json", false),
    );
}
