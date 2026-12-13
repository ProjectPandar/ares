use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use super::{default_placement::report, write_native_presets};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn export_stl_removes_repeated_corner_at_tail_matches_native() {
    compare_in("stl-exact-repeated-corners", "repeat-tail");
}

#[test]
fn export_stl_removes_repeated_corner_in_middle_matches_native() {
    compare_in("stl-exact-repeated-corners", "repeat-middle");
}

#[test]
fn export_stl_removes_repeated_corners_with_recheck_matches_native() {
    compare_in("stl-exact-repeated-corners", "repeat-chain");
}

#[test]
fn export_stl_closed_clean_matches_native() {
    compare_in("stl-exact-repeated-corners", "clean");
}

#[test]
fn export_stl_closed_clean_last_swapped_matches_native() {
    compare_in("stl-exact-repeated-corners", "clean-last-swapped");
}

pub(super) fn compare_in(dir: &str, case: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let source = repo_root().join(format!("tests/parity/{dir}/{case}.stl"));
    fs::copy(&source, root.join(format!("{case}.stl"))).unwrap();
    for (plural, arrange_zero, label) in [
        (false, false, "stl-plain"),
        (false, true, "stl-arrange0"),
        (true, false, "stls-plain"),
        (true, true, "stls-arrange0"),
    ] {
        let exported = format!(
            "{}/obj_1_{case}.stl",
            if plural { "plurals" } else { "report/stl" }
        );
        let run = |side: &str, mut command: Command| {
            let dir = root.join(format!("{case}-{label}-{side}"));
            fs::create_dir_all(dir.join("report")).unwrap();
            if arrange_zero {
                command.args(["--arrange", "0"]);
            }
            command
                .current_dir(&dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--outputdir", "report"]);
            if plural {
                command.args(["--export-stls", "plurals"]);
            } else {
                command.arg("--export-stl");
            }
            command
                .args([
                    "--load-settings",
                    "../machine.json;../process.json",
                    "--load-filaments",
                    "../filament.json",
                ])
                .arg(format!("../{case}.stl"));
            let Output {
                status,
                stdout,
                stderr,
            } = command.output().unwrap();
            fs::write(dir.join("stdout.log"), &stdout).unwrap();
            fs::write(dir.join("stderr.log"), &stderr).unwrap();
            assert_eq!(
                status.code(),
                Some(0),
                "{side} {label} {case}: {}",
                String::from_utf8_lossy(&stderr)
            );
            (dir, stderr)
        };
        let mut native = Command::new(runner.bin());
        native
            .arg("--logfile")
            .arg(root.join(format!("{case}-{label}-native.log")));
        let (native_dir, native_stderr) = run("native", native);
        assert_eq!(native_stderr, b"", "Native stderr {case} {label}");
        let (ares_dir, ares_stderr) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
        assert_eq!(ares_stderr, native_stderr, "stderr {case} {label}");
        let expected = fs::read(native_dir.join(&exported)).unwrap();
        let actual = fs::read(ares_dir.join(&exported)).unwrap();
        assert_eq!(actual.len(), expected.len(), "{exported}");
        assert_eq!(
            actual.iter().zip(&expected).position(|(a, b)| a != b),
            None,
            "first differing byte in {exported}"
        );
        if cfg!(target_os = "linux") {
            let result = Path::new("report/result.json");
            assert_eq!(
                report(&fs::read(ares_dir.join(result)).unwrap()),
                report(&fs::read(native_dir.join(result)).unwrap()),
                "result report {case} {label}"
            );
        }
    }
}
