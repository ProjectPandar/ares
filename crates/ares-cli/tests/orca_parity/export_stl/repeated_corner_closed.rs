use crate::runner::native_command::Command;
use std::process::Output;
use std::{fs, path::Path};

use super::{default_placement::report, write_native_presets};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn export_stl_removes_repeated_corner_at_tail_matches_native() {
    compare_in(
        "tests/parity/stl-exact-repeated-corners",
        "repeat-tail",
        true,
        true,
    );
}

#[test]
fn export_stl_removes_repeated_corner_in_middle_matches_native() {
    compare_in(
        "tests/parity/stl-exact-repeated-corners",
        "repeat-middle",
        true,
        true,
    );
}

#[test]
fn export_stl_removes_repeated_corners_with_recheck_matches_native() {
    compare_in(
        "tests/parity/stl-exact-repeated-corners",
        "repeat-chain",
        true,
        true,
    );
}

#[test]
fn export_stl_closed_clean_matches_native() {
    compare_in(
        "tests/parity/stl-exact-repeated-corners",
        "clean",
        true,
        true,
    );
}

#[test]
fn export_stl_closed_clean_last_swapped_matches_native() {
    compare_in(
        "tests/parity/stl-exact-repeated-corners",
        "clean-last-swapped",
        true,
        true,
    );
}

pub(super) fn compare_in(dir: &str, case: &str, with_orient: bool, with_convert: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let source = repo_root().join(format!("{dir}/{case}.stl"));
    fs::copy(&source, root.join(format!("{case}.stl"))).unwrap();
    for (plural, arrange_zero, orient, convert, label) in [
        (false, false, false, false, "stl-plain"),
        (false, true, false, false, "stl-arrange0"),
        (true, false, false, false, "stls-plain"),
        (true, true, false, false, "stls-arrange0"),
        (false, false, true, false, "stl-orient1"),
        (true, false, true, false, "stls-orient1"),
        (false, true, true, false, "stl-arrange0-orient1"),
        (false, false, false, true, "stl-convert"),
        (true, false, false, true, "stls-convert"),
    ] {
        if orient && !with_orient {
            continue;
        }
        if convert && !with_convert {
            continue;
        }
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
            if orient {
                command.args(["--orient", "1"]);
            }
            if convert {
                command.arg("--convert-unit");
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
        // Native may log Qhull diagnostics on arranged degenerate inputs;
        // the compared contract is the export bytes and the result report.
        let (native_dir, _) = run("native", native);
        let (ares_dir, _) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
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
