use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::default_placement::{inventory, report};
use super::{synthetic_3mf, write_native_presets};
use crate::OrcaRunner;
use crate::runner::repo_root;

#[test]
fn cli_top_level_export_stl_raw_orient_1_repair_matches_native() {
    compare(
        "orient-repair-raw",
        &["Contradiction.stl"],
        &["report/stl/obj_1_Contradiction.stl"],
        false,
        &["--orient", "1", "--repair", "--arrange", "0"],
    );
}

#[test]
fn cli_top_level_export_stl_arranged_orient_1_repair_matches_native() {
    compare(
        "orient-repair-arranged",
        &["Contradiction.stl"],
        &["report/stl/obj_1_Contradiction.stl"],
        false,
        &["--orient", "1", "--repair"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_raw_orient_1_repair_matches_native() {
    compare(
        "orient-repair-plain-raw",
        &["Dirty.3mf"],
        &["report/stl/obj_1_Beta.stl", "report/stl/obj_2_Alpha.stl"],
        false,
        &["--orient", "1", "--repair", "--arrange", "0"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_1_repair_matches_native() {
    compare(
        "orient-repair-plain-arranged",
        &["Dirty.3mf"],
        &["report/stl/obj_1_Beta.stl", "report/stl/obj_2_Alpha.stl"],
        false,
        &["--orient", "1", "--repair"],
    );
}

#[test]
fn cli_top_level_export_stls_raw_orient_1_repair_matches_native() {
    compare(
        "orient-repair-plural-raw",
        &["Contradiction.stl"],
        &["plurals/obj_1_Contradiction.stl"],
        true,
        &["--orient", "1", "--repair", "--arrange", "0"],
    );
}

fn compare(label: &str, inputs: &[&str], outputs: &[&str], plural: bool, extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_inputs(root);
    let input_args: Vec<String> = inputs.iter().map(|name| format!("../{name}")).collect();
    let mut expected: Vec<PathBuf> = outputs.iter().map(PathBuf::from).collect();
    if cfg!(target_os = "linux") {
        expected.push("report/result.json".into());
    }
    expected.sort();
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("{label}-{side}"));
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(extra);
        if plural {
            command.args(["--outputdir", "report", "--export-stls", "plurals"]);
        } else {
            command.args(["--outputdir", "report", "--export-stl"]);
        }
        command
            .args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
            ])
            .args(&input_args);
        let (status, stderr) = super::run_inputs(
            command.as_std_mut(),
            &dir,
            side,
            &input_args,
            &dir.join("tmp"),
        );
        assert_eq!(
            status,
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        let files = inventory(&dir);
        (dir, files, stderr)
    };
    let mut orca = Command::new(runner.bin());
    orca.arg("--logfile")
        .arg(root.join(format!("{label}-native.log")));
    let (native, native_files, expected_stderr) = run("native", orca);
    assert_eq!(expected_stderr, b"", "Native stderr");
    assert_eq!(native_files, expected, "Native inventory");

    let (ares, actual_files, actual_stderr) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual_stderr, expected_stderr, "stderr");
    assert_eq!(actual_files, expected, "complete file inventory");
    for path in &expected {
        let expected_bytes = fs::read(native.join(path)).unwrap();
        let actual = fs::read(ares.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(report(&actual), report(&expected_bytes), "{path:?}");
        } else {
            assert_eq!(actual.len(), expected_bytes.len(), "{path:?}");
            assert_eq!(
                actual.iter().zip(&expected_bytes).position(|(a, b)| a != b),
                None,
                "first differing byte in {path:?}"
            );
        }
    }
}

fn write_inputs(dir: &Path) {
    let fixture =
        repo_root().join("tests/parity/stl-closed-import-repair/contradiction-rollback.stl");
    fs::write(dir.join("Contradiction.stl"), fs::read(fixture).unwrap()).unwrap();
    fs::write(dir.join("Dirty.3mf"), synthetic_3mf(true, false)).unwrap();
    write_native_presets(dir);
}
