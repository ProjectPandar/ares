//! Published-file CLI parity: `OrcaSlicer.cpp` has no published branch, so
//! both command lines ignore the payload and must produce the same results.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::{native_environment, orca_job_appdir};
use serde_json::{Value, json};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/published-load/published-cube.3mf")
}

fn run(binary: &Path, cwd: &Path, temp: &Path, args: &[&str], appdir: Option<&Path>) -> Output {
    let mut command = Command::new(binary);
    command
        .current_dir(cwd)
        .env("TMPDIR", temp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args);
    if let Some(appdir) = appdir {
        command
            .env("ORCA_250_JOB_APPDIR", appdir)
            .env("ORCA_JOB_APPDIR", appdir);
    }
    command.output().unwrap()
}

fn compare(
    args: &[&str],
    artifacts: &Path,
    native: &Path,
    native_appdir: &Path,
) -> (Output, Output) {
    let native_dir = artifacts.join("native");
    let ares_dir = artifacts.join("ares");
    let temp = artifacts.join("tmp");
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    fs::create_dir_all(&temp).unwrap();
    let expected = run(native, &native_dir, &temp, args, Some(native_appdir));
    let actual = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &temp,
        args,
        None,
    );
    fs::write(native_dir.join("stdout"), &expected.stdout).unwrap();
    fs::write(native_dir.join("stderr"), &expected.stderr).unwrap();
    fs::write(ares_dir.join("stdout"), &actual.stdout).unwrap();
    fs::write(ares_dir.join("stderr"), &actual.stderr).unwrap();
    assert_eq!(
        actual.status.code(),
        expected.status.code(),
        "exit status for {args:?}"
    );
    assert_eq!(actual.stdout, expected.stdout, "stdout for {args:?}");
    assert_eq!(actual.stderr, expected.stderr, "stderr for {args:?}");
    (expected, actual)
}

#[test]
fn published_file_export_settings_matches_native_cli() {
    let Some(native) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = PathBuf::from(native_environment::value("ARES_PARITY_ARTIFACT_ROOT").unwrap());
    fs::create_dir_all(&root).unwrap();
    let artifacts = tempfile::Builder::new()
        .prefix("published-cli-export-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    let appdir = orca_job_appdir::job_appdir(artifacts.join("native-app"));
    let input = fixture();
    let input = input.to_str().unwrap();
    let (expected, actual) = compare(
        &["--datadir", "data", "--export-settings", "-", input],
        &artifacts,
        &native,
        &appdir,
    );
    assert!(expected.status.success());
    assert!(actual.stdout.starts_with(b"{\n\t\"accel_to_decel_enable\""));
    let text = String::from_utf8_lossy(&actual.stdout);
    assert!(text.contains("\"layer_height\": \"0.2\""));
    assert!(text.contains("\"wall_loops\": \"2\""));
}

fn write_presets(dir: &Path) {
    let printer = "Bambu Lab X1 Carbon 0.4 nozzle";
    let profiles = crate::presets::VendorProfiles::load(
        &crate::runner::repo_root().join("OrcaSlicer/resources/profiles"),
        "BBL",
    )
    .unwrap();
    let process = profiles.compatible_process(printer).unwrap();
    let filament = profiles.compatible_filament(printer).unwrap();
    for (kind, mut fields) in [
        ("machine", profiles.machine(printer).unwrap()),
        ("process", profiles.process(&process).unwrap()),
        ("filament", profiles.filament(&filament).unwrap()),
    ] {
        fields.extend([
            ("type".into(), json!(kind)),
            ("from".into(), json!("system")),
            ("instantiation".into(), json!("true")),
        ]);
        fs::write(
            dir.join(format!("{kind}.json")),
            serde_json::to_vec(&Value::Object(fields)).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn published_file_slice_matches_native_cli() {
    let Some(native) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = PathBuf::from(native_environment::value("ARES_PARITY_ARTIFACT_ROOT").unwrap());
    fs::create_dir_all(&root).unwrap();
    let artifacts = tempfile::Builder::new()
        .prefix("published-cli-slice-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    let appdir = orca_job_appdir::job_appdir(artifacts.join("native-app"));
    let input = fixture();
    let input = input.to_str().unwrap();
    let native_dir = artifacts.join("native");
    let ares_dir = artifacts.join("ares");
    let temp = artifacts.join("tmp");
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    fs::create_dir_all(&temp).unwrap();
    write_presets(&native_dir);
    write_presets(&ares_dir);
    let args = [
        "--datadir",
        "data",
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
        "--slice",
        "1",
        "--export-3mf",
        "export.3mf",
        input,
    ];
    let expected = run(&native, &native_dir, &temp, &args, Some(&appdir));
    let actual = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &temp,
        &args,
        None,
    );
    fs::write(native_dir.join("stdout"), &expected.stdout).unwrap();
    fs::write(native_dir.join("stderr"), &expected.stderr).unwrap();
    fs::write(ares_dir.join("stdout"), &actual.stdout).unwrap();
    fs::write(ares_dir.join("stderr"), &actual.stderr).unwrap();
    assert_eq!(actual.status.code(), expected.status.code(), "exit status");
    assert_eq!(actual.status.code(), Some(0), "published slice failed");
    super::export_3mf_sliced::compare_sliced_archives(
        &native_dir.join("export.3mf"),
        &ares_dir.join("export.3mf"),
    );
}
