#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

#[test]
fn cli_export_settings_stl_file_without_slicing() {
    compare(
        &["--export-settings", "out/settings.json"],
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_before_slice() {
    compare(
        &[
            "--export-settings",
            "out/settings.json",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        0,
        &["out/plate_1.gcode", "out/result.json", "out/settings.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_after_slice() {
    compare(
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-settings",
            "out/settings.json",
        ],
        0,
        &["out/plate_1.gcode", "out/result.json", "out/settings.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_survives_a_later_slice_error() {
    compare(
        &[
            "--export-settings",
            "out/settings.json",
            "--mtcpp",
            "11",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        197,
        &["00000.log", "out/result.json", "out/settings.json"],
    );
}

#[test]
fn cli_export_settings_stl_file_not_written_after_a_slice_error() {
    compare(
        &[
            "--mtcpp",
            "11",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-settings",
            "out/settings.json",
        ],
        197,
        &["00000.log", "out/result.json"],
    );
}

#[test]
fn cli_export_settings_stl_stdout_is_only_the_json_document() {
    compare(&["--export-settings", "-"], 0, &["result.json"]);
}

#[test]
fn cli_export_settings_stl_stdout_conflicts_with_slice() {
    compare(
        &[
            "--export-settings",
            "-",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        254,
        &["out/result.json"],
    );
}

#[test]
fn cli_export_settings_stl_stdout_conflicts_with_arrange() {
    compare(
        &["--export-settings", "-", "--arrange", "0"],
        254,
        &["result.json"],
    );
}

#[test]
fn cli_export_settings_stl_rejects_out_of_range_ints() {
    compare_range("initial_layer_fan_speed", "150", "filament");
}

#[test]
fn cli_export_settings_stl_rejects_out_of_range_ints_nullable() {
    compare_range("filament_flush_temp", "215", "filament_nullable");
}

#[test]
fn cli_export_settings_stl_rejects_out_of_range_floats() {
    compare_range("nozzle_diameter", "101", "machine");
}

#[test]
fn cli_export_settings_stl_rejects_out_of_range_scalar_int() {
    compare_range("top_shell_layers", "-1", "process");
}

#[test]
fn cli_export_settings_stl_file_validation_reports_invalid_values() {
    compare_file_validation(
        "150",
        (238, -18),
        Some("Invalid parameter value(s) included in the 3mf file."),
    );
}

#[test]
fn cli_export_settings_stl_file_validation_writes_valid_settings() {
    compare_file_validation("40", (0, 0), None);
}

fn compare_file_validation(
    fan_speed: &str,
    (exit, return_code): (i32, i32),
    message: Option<&str>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-export-settings-file-validation-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    super::cli_mtcpp::write_fixture(&root, true);
    set_range_value(&root, "initial_layer_fan_speed", fan_speed, "filament");
    let args = ["--export-settings", "out/settings.json"];
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);

    for (engine, output) in [("Native", native), ("Ares", ares)] {
        assert_eq!(output.exit, Some(exit), "{engine} exit: {root:?}");
        let report: Value = serde_json::from_slice(&output.report).unwrap();
        assert_eq!(report["return_code"], return_code, "{engine}: {root:?}");
        if let Some(message) = message {
            assert_eq!(report["error_string"], message, "{engine}: {root:?}");
        }
        assert_eq!(output.settings.is_some(), exit == 0, "{engine}: {root:?}");
    }
}

fn compare_range(key: &str, value: &str, location: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-export-settings-range-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    super::cli_mtcpp::write_fixture(root.path(), true);
    set_range_value(root.path(), key, value, location);
    let filaments = if location == "filament_nullable" {
        vec![
            root.path().join("filament.json"),
            root.path().join("filament-2.json"),
        ]
    } else {
        vec![root.path().join("filament.json")]
    };
    let expected = 238;
    for args in [
        vec!["--slice", "1", "--outputdir", "out"],
        vec!["--export-settings", "out/settings.json"],
    ] {
        let route = if args[0] == "--export-settings" {
            "export"
        } else {
            "slice"
        };
        let native = run_with_filaments(
            runner.bin(),
            root.path(),
            &format!("native-{route}"),
            &args,
            &filaments,
        );
        let ares = run_with_filaments(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            root.path(),
            &format!("ares-{route}"),
            &args,
            &filaments,
        );
        assert_eq!(native.exit, Some(expected), "Native {key} {args:?}");
        if args[0] == "--export-settings" {
            assert_ne!(ares.exit, Some(0), "Ares accepted {key} {args:?}");
        } else {
            assert_eq!(ares.exit, native.exit, "Ares {key} {args:?}");
        }
        assert!(
            String::from_utf8_lossy(&ares.stderr).contains(key),
            "Ares did not name {key}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
    }
}

fn set_range_value(root: &Path, key: &str, value: &str, location: &str) {
    let file = match location {
        "machine" => "machine.json",
        "process" => "process.json",
        _ => "filament.json",
    };
    let path = root.join(file);
    let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    if location == "process" {
        document[key] = value.into();
    } else {
        document[key] = json!([value]);
    }
    fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    if location == "filament_nullable" {
        document["name"] = "Synthetic PLA 2".into();
        document[key] = json!(["nil"]);
        fs::write(
            root.join("filament-2.json"),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();
    }
}

fn compare(args: &[&str], exit: i32, inventory: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-export-settings-stl-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    super::cli_mtcpp::write_fixture(&root, true);
    let native = run(runner.bin(), &root, "native", args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", args);

    assert_eq!(native.exit, Some(exit), "{root:?}");
    assert_eq!(native.inventory, inventory, "{root:?}");
    let report: Value = serde_json::from_slice(&native.report).unwrap();
    assert_eq!(
        report["return_code"],
        if exit == 0 { 0 } else { exit - 256 }
    );
    if let Some(settings) = &native.settings {
        let settings: Value = serde_json::from_slice(settings).unwrap();
        assert_eq!(settings["printer_settings_id"], "Synthetic single nozzle");
        assert_eq!(settings["print_settings_id"], "Synthetic walls");
        assert_eq!(settings["filament_settings_id"], json!(["Synthetic PLA"]));
        assert_eq!(settings["layer_height"], "0.2");
    }

    assert_eq!(ares.exit, native.exit, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.inventory, native.inventory, "{root:?}");
    assert!(
        ares.report == native.report,
        "result.json differs: {root:?}"
    );
    assert!(
        ares.settings == native.settings,
        "settings bytes differ: {root:?}"
    );
    assert!(ares.stdout == native.stdout, "stdout differs: {root:?}");
    assert!(
        ares.diagnostic == native.diagnostic,
        "00000.log differs: {root:?}"
    );
}

struct Artifacts {
    exit: Option<i32>,
    stderr: Vec<u8>,
    stdout: Vec<u8>,
    inventory: Vec<String>,
    report: Vec<u8>,
    settings: Option<Vec<u8>>,
    diagnostic: Option<Vec<u8>>,
}

fn run(bin: &Path, root: &Path, engine: &str, args: &[&str]) -> Artifacts {
    run_with_filaments(bin, root, engine, args, &[root.join("filament.json")])
}

fn run_with_filaments(
    bin: &Path,
    root: &Path,
    engine: &str,
    args: &[&str],
    filaments: &[PathBuf],
) -> Artifacts {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    let out = cwd.join("out");
    let tmp = work.join("tmp");
    fs::create_dir_all(&out).unwrap();
    fs::create_dir(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", tmp)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(args)
            .arg("--load-settings")
            .arg(format!(
                "{};{}",
                root.join("machine.json").display(),
                root.join("process.json").display()
            ))
            .arg("--load-filaments")
            .arg(
                filaments
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(";"),
            )
            .arg(root.join("first.stl")),
    );
    let exit = result.status.code();
    fs::write(work.join("exit"), format!("{exit:?}\n")).unwrap();
    fs::write(work.join("stderr"), &result.stderr).unwrap();
    fs::write(work.join("stdout"), &result.stdout).unwrap();
    let mut inventory = fs::read_dir(&cwd)
        .unwrap()
        .chain(fs::read_dir(&out).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path != &out)
        .map(|path| {
            path.strip_prefix(&cwd)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    inventory.sort_unstable();
    let report = fs::read(out.join("result.json"))
        .or_else(|_| fs::read(cwd.join("result.json")))
        .map(|bytes| result_comparison_bytes(&bytes))
        .unwrap_or_default();
    let settings = if args.contains(&"-") && exit == Some(0) {
        Some(result.stdout.clone())
    } else {
        fs::read(out.join("settings.json")).ok()
    };
    Artifacts {
        exit,
        stderr: result.stderr,
        stdout: result.stdout,
        inventory,
        report,
        settings,
        diagnostic: fs::read(cwd.join("00000.log")).ok(),
    }
}
