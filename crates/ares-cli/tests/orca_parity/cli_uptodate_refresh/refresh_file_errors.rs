//! Refresh-file loading order, missing files, manifest resolution and replacement gating
//! (`OrcaSlicer.cpp:2121-2275,2539-2735`).
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

use serde_json::{Value, json};

use super::artifact_dir;
use crate::{
    load_settings_cli::banner_normalized,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

struct Outcome {
    root: PathBuf,
    native_cwd: PathBuf,
    ares_cwd: PathBuf,
    native: Output,
    ares: Output,
}

fn run_pair(
    runner: &OrcaRunner,
    case: &str,
    input: &str,
    files: &[(&str, Vec<u8>)],
    argv: &[&str],
) -> Outcome {
    let root = artifact_dir().join(case);
    let shared = root.join("shared");
    let native_cwd = root.join("native");
    let ares_cwd = root.join("ares");
    for dir in [&shared, &native_cwd, &ares_cwd] {
        fs::create_dir_all(dir).unwrap();
        fs::create_dir_all(dir.join("out")).unwrap();
    }
    for (name, bytes) in files {
        fs::write(shared.join(name), bytes).unwrap();
    }
    let input = repo_root().join(input);
    let resources = repo_root().join("OrcaSlicer/resources");
    let native = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&native_cwd)
            .args(argv)
            .args(["--slice", "1", "--outputdir", "out"])
            .arg(&input),
    );
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&ares_cwd)
        .arg("slice")
        .arg("--resources-dir")
        .arg(resources)
        .args(argv)
        .arg("-o")
        .arg("out/plate_1.gcode")
        .arg(&input)
        .output()
        .unwrap();
    Outcome {
        root,
        native_cwd,
        ares_cwd,
        native,
        ares,
    }
}

impl Outcome {
    fn assert_same(&self, code: i32, log_exists: bool, report_exists: bool) {
        assert_eq!(
            self.native.status.code(),
            Some(code),
            "native status {:?}: {}",
            self.root,
            String::from_utf8_lossy(&self.native.stderr)
        );
        assert_eq!(
            self.ares.status.code(),
            Some(code),
            "ares status {:?}: {}",
            self.root,
            String::from_utf8_lossy(&self.ares.stderr)
        );
        assert_eq!(
            self.ares.stdout, self.native.stdout,
            "stdout {:?}",
            self.root
        );
        assert_eq!(
            self.ares.stderr, self.native.stderr,
            "stderr {:?}",
            self.root
        );
        let native_log = self.native_cwd.join("00000.log");
        let ares_log = self.ares_cwd.join("00000.log");
        assert_eq!(
            native_log.is_file(),
            log_exists,
            "native log presence {:?}",
            self.root
        );
        assert_eq!(
            ares_log.is_file(),
            log_exists,
            "ares log presence {:?}",
            self.root
        );
        if log_exists {
            assert_eq!(
                fs::read(&ares_log).unwrap(),
                fs::read(&native_log).unwrap(),
                "log {:?}",
                self.root
            );
        }
        let native_report = self.native_cwd.join("out/result.json");
        let ares_report = self.ares_cwd.join("out/result.json");
        assert_eq!(
            native_report.is_file(),
            report_exists,
            "native report presence {:?}",
            self.root
        );
        assert_eq!(
            ares_report.is_file(),
            report_exists,
            "ares report presence {:?}",
            self.root
        );
        if report_exists {
            assert_eq!(
                result_comparison_bytes(&fs::read(&ares_report).unwrap()),
                result_comparison_bytes(&fs::read(&native_report).unwrap()),
                "report {:?}",
                self.root
            );
        }
        assert!(!self.native_cwd.join("out/plate_1.gcode").exists());
        assert!(!self.ares_cwd.join("out/plate_1.gcode").exists());
    }
}

fn process_bytes(name: &str) -> Vec<u8> {
    let path =
        repo_root().join("OrcaSlicer/resources/profiles/BBL/process/0.20mm Standard @BBL X1C.json");
    let mut value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("inherits");
    value["name"] = json!(name);
    serde_json::to_vec(&value).unwrap()
}

fn flat_process() -> Vec<u8> {
    process_bytes("0.20mm Standard @BBL X1C")
}

fn wrong_process() -> Vec<u8> {
    process_bytes("Other process")
}

#[test]
fn refresh_settings_checks_name_before_reading_later_missing_file() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir().join("order");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let wrong = shared.join("wrong-process.json");
    fs::write(&wrong, wrong_process()).unwrap();
    let missing = shared.join("missing-next.json");
    let list = format!("{};{}", wrong.display(), missing.display());
    let outcome = run_pair(
        &runner,
        "order",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
        &[],
        &["--uptodate", "--uptodate-settings", &list],
    );
    outcome.assert_same(251, true, true);
}

#[test]
fn refresh_filaments_check_name_before_reading_later_missing_file() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir().join("filament-order");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let source = repo_root()
        .join("OrcaSlicer/resources/profiles/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let mut value: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("inherits");
    value["name"] = json!("Other filament");
    let wrong = shared.join("wrong-filament.json");
    fs::write(&wrong, serde_json::to_vec(&value).unwrap()).unwrap();
    let missing = shared.join("missing-next.json");
    let list = format!("{};{}", wrong.display(), missing.display());
    let outcome = run_pair(
        &runner,
        "filament-order",
        "tests/parity/bbl-jerk-tail-precision/fractional-z-exact.3mf",
        &[],
        &["--uptodate", "--uptodate-filaments", &list],
    );
    outcome.assert_same(251, true, true);
}

#[test]
fn refresh_settings_missing_file_is_file_not_found() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir().join("missing-settings");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let process = shared.join("process.json");
    fs::write(&process, flat_process()).unwrap();
    let missing = shared.join("absent.json");
    let list = format!("{};{}", process.display(), missing.display());
    let outcome = run_pair(
        &runner,
        "missing-settings",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
        &[],
        &["--uptodate", "--uptodate-settings", &list],
    );
    outcome.assert_same(253, false, true);
}

#[test]
fn refresh_filaments_missing_file_is_file_not_found() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir().join("missing-filaments");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let missing = shared.join("absent.json");
    let outcome = run_pair(
        &runner,
        "missing-filaments",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
        &[],
        &[
            "--uptodate",
            "--uptodate-filaments",
            missing.to_str().unwrap(),
        ],
    );
    outcome.assert_same(253, true, true);
}

#[test]
fn copied_system_presets_outside_profiles_are_rejected() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = fs::read(profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json")).unwrap();
    let filament = fs::read(profiles.join("filament/Bambu PLA Basic @BBL X1C.json")).unwrap();
    let root = artifact_dir().join("copied");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let machine_path = shared.join("copied-machine.json");
    let filament_path = shared.join("copied-filament.json");
    fs::write(&machine_path, machine).unwrap();
    fs::write(&filament_path, filament).unwrap();
    let settings = run_pair(
        &runner,
        "copied-settings",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
        &[],
        &[
            "--uptodate",
            "--uptodate-settings",
            machine_path.to_str().unwrap(),
        ],
    );
    settings.assert_same(251, false, true);
    let copied_list = format!("{};{}", filament_path.display(), filament_path.display());
    let filaments = run_pair(
        &runner,
        "copied-filaments",
        "tests/parity/bbl-jerk-tail-precision/fractional-z-exact.3mf",
        &[],
        &["--uptodate", "--uptodate-filaments", &copied_list],
    );
    filaments.assert_same(251, true, true);
}

#[test]
fn flat_process_without_inherits_is_accepted() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir().join("flat");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let process = shared.join("flat-process.json");
    fs::write(&process, flat_process()).unwrap();
    let outcome = run_pair(
        &runner,
        "flat",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
        &[],
        &[
            "--uptodate",
            "--uptodate-settings",
            process.to_str().unwrap(),
        ],
    );
    assert_eq!(outcome.native.status.code(), Some(0), "{:?}", outcome.root);
    assert_eq!(outcome.ares.status.code(), Some(0), "{:?}", outcome.root);
}

#[test]
fn user_process_with_inherits_uses_user_resolution() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir().join("user");
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    let mut value: Value = serde_json::from_slice(&flat_process()).unwrap();
    value["from"] = json!("User");
    value["inherits"] = json!("0.20mm Standard @BBL X1C");
    let user = shared.join("user-process.json");
    fs::write(&user, serde_json::to_vec(&value).unwrap()).unwrap();
    let outcome = run_pair(
        &runner,
        "user",
        "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
        &[],
        &["--uptodate", "--uptodate-settings", user.to_str().unwrap()],
    );
    outcome.assert_same(251, false, true);
}

#[test]
fn uptodate_filaments_is_inactive_with_load_filaments() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let filament = repo_root()
        .join("OrcaSlicer/resources/profiles/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let filament = filament.to_str().unwrap();
    for (case, uptodate) in [
        ("count", "a;b"),
        ("missing", "/nope.json"),
        ("extra", "a;b;c"),
    ] {
        let outcome = run_pair(
            &runner,
            case,
            "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
            &[],
            &[
                "--uptodate",
                "--uptodate-filaments",
                uptodate,
                "--load-filaments",
                filament,
            ],
        );
        assert_eq!(
            outcome.native.status.code(),
            Some(0),
            "native {case}: {:?}",
            outcome.root
        );
        assert_eq!(
            outcome.ares.status.code(),
            Some(0),
            "ares {case}: {:?}",
            outcome.root
        );
        let native = fs::read(outcome.native_cwd.join("out/plate_1.gcode")).unwrap();
        let ares = fs::read(outcome.ares_cwd.join("out/plate_1.gcode")).unwrap();
        assert!(
            banner_normalized(&native) == banner_normalized(&ares),
            "gcode {case}: {:?}",
            outcome.root
        );
    }
}
