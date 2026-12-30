//! Published-file CLI parity: `OrcaSlicer.cpp` has no published branch, so
//! both command lines ignore the payload and must produce the same results.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::{native_environment, orca_job_appdir};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/published-load/published-cube.3mf")
}

fn run(binary: &Path, cwd: &Path, temp: &Path, args: &[&str], appdir: Option<&Path>) -> Output {
    let mut command = Command::new(binary);
    command.current_dir(cwd).env("TMPDIR", temp).args(args);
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
    let native_out = artifacts.join("native-out");
    let ares_out = artifacts.join("ares-out");
    fs::create_dir_all(&native_out).unwrap();
    fs::create_dir_all(&ares_out).unwrap();
    let native_dir = artifacts.join("native");
    let ares_dir = artifacts.join("ares");
    let temp = artifacts.join("tmp");
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    fs::create_dir_all(&temp).unwrap();
    let expected = run(
        &native,
        &native_dir,
        &temp,
        &[
            "--datadir",
            "data",
            "--slice",
            "0",
            "--outputdir",
            native_out.to_str().unwrap(),
            input,
        ],
        Some(&appdir),
    );
    let actual = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &temp,
        &[
            "--datadir",
            "data",
            "--slice",
            "0",
            "--outputdir",
            ares_out.to_str().unwrap(),
            input,
        ],
        None,
    );
    assert_eq!(actual.status.code(), expected.status.code(), "exit status");
    assert_eq!(actual.stdout, expected.stdout, "stdout");
    assert_eq!(actual.stderr, expected.stderr, "stderr");
    let expected_files = fs::read_dir(&native_out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    let actual_files = fs::read_dir(&ares_out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    assert_eq!(actual_files, expected_files, "output files");
    for name in expected_files {
        if name == "result.json" {
            let mut actual_json: serde_json::Value =
                serde_json::from_slice(&fs::read(ares_out.join(&name)).unwrap()).unwrap();
            let mut expected_json: serde_json::Value =
                serde_json::from_slice(&fs::read(native_out.join(&name)).unwrap()).unwrap();
            for field in ["prepare_time", "export_time"] {
                actual_json.as_object_mut().unwrap().remove(field);
                expected_json.as_object_mut().unwrap().remove(field);
            }
            assert_eq!(actual_json, expected_json, "result.json");
            continue;
        }
        assert_eq!(
            fs::read(ares_out.join(&name)).unwrap(),
            fs::read(native_out.join(&name)).unwrap(),
            "{}",
            name.to_string_lossy()
        );
    }
}
