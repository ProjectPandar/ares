//! Machine-switch default-process gate (`OrcaSlicer.cpp:3466-3481`).
//!
//! When a BBL-family 3MF switches to an incompatible machine without a loaded
//! process preset and either the extruder count or variant count changes,
//! Native requires the new machine's `default_print_profile`: empty exits `-5`
//! (`251`, `CLI_CONFIG_FILE_ERROR`), and a missing
//! `<resources>/profiles/BBL/process_full/<profile>.json` exits `-3` (`253`,
//! `CLI_FILE_NOT_FOUND`) across `--export-3mf`, `--export-settings`, `--slice`,
//! and `--info`.
#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    artifacts,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const MISSING_SETTING: &str = "operator(): can not find setting file: ";
const REAR_TARGET: &str = "tests/parity/rear-seam-visibility/rear-target.3mf";
const MK4_PROJECT: &str =
    "tests/parity/validation/cli-exit/custom-gcode/mk4-interpolate-table-range.3mf";
const FIXED_OFF: &str = "tests/parity/mixed-overhang-reference-flow/fixed-off.3mf";
const FLAT_MACHINE: &str = "tests/parity/validation/cli-exit/compat17/machine-different-name.json";
const H2D_MACHINE: &str = "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab H2D 0.4 nozzle.json";
const H2D_PROCESS: &str = "OrcaSlicer/resources/profiles/BBL/process/0.20mm Standard @BBL H2D.json";
const A1_MINI_MACHINE: &str =
    "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab A1 mini 0.4 nozzle.json";
const ENDER3_MACHINE: &str =
    "OrcaSlicer/resources/profiles/Creality/machine/Creality Ender-3 0.4 nozzle.json";

#[derive(Clone, Copy)]
enum Action {
    Export3mf,
    ExportSettings,
    Slice1,
    Info,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Export3mf => "export-3mf",
            Self::ExportSettings => "export-settings",
            Self::Slice1 => "slice-1",
            Self::Info => "info",
        }
    }

    fn args(self, settings: &str, project: &Path, outdir: &Path) -> Vec<String> {
        let mut argv = vec!["--load-settings".to_owned(), settings.to_owned()];
        match self {
            Self::Export3mf => {
                argv.push("--export-3mf".to_owned());
                argv.push("exported.3mf".to_owned());
            }
            Self::ExportSettings => {
                argv.push("--export-settings".to_owned());
                argv.push("exported.json".to_owned());
            }
            Self::Slice1 => {
                argv.push("--slice".to_owned());
                argv.push("1".to_owned());
            }
            Self::Info => {
                argv.push("--info".to_owned());
            }
        }
        argv.push("--outputdir".to_owned());
        argv.push(outdir.to_string_lossy().into_owned());
        argv.push(project.to_string_lossy().into_owned());
        argv
    }

    fn expected_artifact(self, outdir: &Path) -> Option<PathBuf> {
        match self {
            Self::Export3mf => Some(outdir.join("exported.3mf")),
            Self::ExportSettings => Some(outdir.join("exported.json")),
            Self::Slice1 => Some(outdir.join("plate_1.gcode")),
            Self::Info => None,
        }
    }
}

fn case_root(prefix: &str) -> PathBuf {
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    for side in ["native", "ares"] {
        fs::create_dir(root.join(side)).unwrap();
    }
    root
}

fn run_side(bin: &Path, cwd: &Path, argv: &[String]) -> Output {
    Command::new(bin)
        .current_dir(cwd)
        .args(argv)
        .output()
        .unwrap()
}

fn assert_missing_setting_stderr(stderr: &[u8], expected_tail: &str, context: &str) {
    let text = std::str::from_utf8(stderr).unwrap();
    assert!(
        text.starts_with(MISSING_SETTING) && text.ends_with(expected_tail),
        "{context}: expected `{MISSING_SETTING}...{expected_tail}`, got `{text:?}`"
    );
}

fn compare_missing_default_process(
    runner: &OrcaRunner,
    case: &str,
    (project, settings): (&Path, &str),
    action: Action,
    expected_profile: &str,
) {
    let root = case_root(&format!("machine-switch-{case}-{}-", action.label()));
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    let native_argv = action.args(settings, project, &native_dir);
    let ares_argv = action.args(settings, project, &ares_dir);
    let native = run_side(runner.bin(), &native_dir, &native_argv);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_dir, &ares_argv);
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();

    assert_eq!(native.status.code(), Some(253), "Native exit: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit mismatch: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "stdout mismatch: {root:?}");
    let tail = format!("/profiles/BBL/process_full/{expected_profile}.json\n");
    assert_missing_setting_stderr(&native.stderr, &tail, &format!("Native stderr {root:?}"));
    assert_missing_setting_stderr(&ares.stderr, &tail, &format!("Ares stderr {root:?}"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json mismatch: {root:?}"
    );
    if let Some(artifact) = action.expected_artifact(&ares_dir) {
        assert!(
            !artifact.exists(),
            "unexpected artifact on -3: {artifact:?}"
        );
    }
}

fn compare_empty_default_process(
    runner: &OrcaRunner,
    case: &str,
    project: &Path,
    settings: &str,
    action: Action,
) {
    let root = case_root(&format!("machine-switch-empty-{case}-{}-", action.label()));
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    let native_argv = action.args(settings, project, &native_dir);
    let ares_argv = action.args(settings, project, &ares_dir);
    let native = run_side(runner.bin(), &native_dir, &native_argv);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_dir, &ares_argv);
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();

    assert_eq!(native.status.code(), Some(251), "Native exit: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit mismatch: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "stdout mismatch: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr mismatch: {root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json mismatch: {root:?}"
    );
    if let Some(artifact) = action.expected_artifact(&ares_dir) {
        assert!(
            !artifact.exists(),
            "unexpected artifact on -5: {artifact:?}"
        );
    }
}

#[test]
fn machine_switch_single_to_dual_nozzle_missing_default_process_matches_native_across_actions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = repo_root().join(REAR_TARGET);
    let h2d = repo_root().join(H2D_MACHINE).to_string_lossy().into_owned();
    for action in [
        Action::Export3mf,
        Action::ExportSettings,
        Action::Slice1,
        Action::Info,
    ] {
        compare_missing_default_process(
            &runner,
            "rear-h2d",
            (&project, &h2d),
            action,
            "0.20mm Standard @BBL H2D",
        );
    }
}

#[test]
fn machine_switch_two_variants_to_single_variant_matches_native_and_keeps_upward_report() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let ender3 = repo_root()
        .join(ENDER3_MACHINE)
        .to_string_lossy()
        .into_owned();
    let mk4 = repo_root().join(MK4_PROJECT);
    for action in [Action::Export3mf, Action::ExportSettings] {
        compare_missing_default_process(
            &runner,
            "mk4-ender3",
            (&mk4, &ender3),
            action,
            "0.20mm Standard @Creality Ender3",
        );
    }
    let fixed_off = repo_root().join(FIXED_OFF);
    for action in [Action::Export3mf, Action::ExportSettings, Action::Info] {
        compare_missing_default_process(
            &runner,
            "fixed-off-ender3",
            (&fixed_off, &ender3),
            action,
            "0.20mm Standard @Creality Ender3",
        );
    }
}

#[test]
fn machine_switch_empty_or_absent_default_print_profile_exits_251_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("machine-switch-empty-fixtures-");
    let source = fs::read(repo_root().join(FLAT_MACHINE)).unwrap();
    let mut empty_machine: Value = serde_json::from_slice(&source).unwrap();
    empty_machine["printer_extruder_variant"] = json!(["Direct Drive Standard"]);
    empty_machine["default_print_profile"] = json!("");
    let empty_path = root.join("empty-default.json");
    fs::write(&empty_path, serde_json::to_vec(&empty_machine).unwrap()).unwrap();

    let mut absent_machine = empty_machine;
    absent_machine
        .as_object_mut()
        .unwrap()
        .remove("default_print_profile");
    let absent_path = root.join("absent-default.json");
    fs::write(&absent_path, serde_json::to_vec(&absent_machine).unwrap()).unwrap();

    let mk4 = repo_root().join(MK4_PROJECT);
    let empty_str = empty_path.to_string_lossy().into_owned();
    let absent_str = absent_path.to_string_lossy().into_owned();
    for action in [Action::Export3mf, Action::ExportSettings, Action::Info] {
        compare_empty_default_process(&runner, "empty", &mk4, &empty_str, action);
    }
    compare_empty_default_process(&runner, "absent", &mk4, &absent_str, Action::ExportSettings);
}

#[test]
fn machine_switch_controls_without_variant_change_or_with_loaded_process_succeed_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let rear = repo_root().join(REAR_TARGET);
    let a1_mini = repo_root()
        .join(A1_MINI_MACHINE)
        .to_string_lossy()
        .into_owned();
    let h2d_pair = format!(
        "{};{}",
        repo_root().join(H2D_MACHINE).display(),
        repo_root().join(H2D_PROCESS).display()
    );
    let mk4 = repo_root().join(MK4_PROJECT);
    let flat = repo_root()
        .join(FLAT_MACHINE)
        .to_string_lossy()
        .into_owned();

    for (name, project, settings, action) in [
        ("same-variant-count", &rear, a1_mini, Action::Export3mf),
        ("loaded-process-h2d", &rear, h2d_pair, Action::Export3mf),
        (
            "flattened-no-variant-key",
            &mk4,
            flat,
            Action::ExportSettings,
        ),
    ] {
        let root = case_root(&format!("machine-switch-ctrl-{name}-"));
        let native_dir = root.join("native");
        let ares_dir = root.join("ares");
        let native = run_side(
            runner.bin(),
            &native_dir,
            &action.args(&settings, project, &native_dir),
        );
        let ares = run_side(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_dir,
            &action.args(&settings, project, &ares_dir),
        );
        assert_eq!(
            native.status.code(),
            Some(0),
            "Native control {name}: {root:?}"
        );
        assert_eq!(
            ares.status.code(),
            Some(0),
            "Ares control {name}: {root:?}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "control result.json mismatch ({name}): {root:?}"
        );
    }
}
