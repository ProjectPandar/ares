use crate::runner::native_command::Command;
use std::process::Output;
use std::{fs, path::Path};

use super::{default_placement::report, repeated_corner_closed::compare_in};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn export_stl_arranged_convert_tiny_cube_with_presets_matches_native() {
    compare_in("tests/parity/inspect-paint-tiny", "tiny-cube", false, true);
}

#[test]
fn export_stl_arranged_convert_float_volume_with_presets_matches_native() {
    compare_in(
        "tests/parity/stl-closed-import-repair",
        "float-volume",
        false,
        true,
    );
}

#[test]
fn export_stl_arranged_convert_tiny_with_presets_matches_native() {
    compare_in("tests/parity/stl-export-orient", "tiny", false, true);
}

/// Arranged `--convert-unit` at the default profile (no load-settings):
/// items the arrangement cannot place keep their loaded transform and
/// still export, byte-equal to live Native.
#[test]
fn export_stl_arranged_convert_unplaced_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for (dir, case) in [
        ("tests/parity/inspect-paint-tiny", "tiny-cube"),
        ("tests/parity/stl-closed-import-repair", "float-volume"),
        ("tests/parity/stl-export-orient", "tiny"),
        ("tests/profiles/filament-gcode-slots", "sparse-runtime"),
    ] {
        fs::copy(
            repo_root().join(format!("{dir}/{case}.stl")),
            root.join(format!("{case}.stl")),
        )
        .unwrap();
        let exported = format!("report/stl/obj_1_{case}.stl");
        let run = |side: &str, mut command: Command| {
            let dir = root.join(format!("{case}-convert-{side}"));
            fs::create_dir_all(dir.join("report")).unwrap();
            command
                .current_dir(&dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--convert-unit"])
                .args([
                    "--outputdir",
                    "report",
                    "--export-stl",
                    &format!("../{case}.stl"),
                ]);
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
                "{side} convert {case}: {}",
                String::from_utf8_lossy(&stderr)
            );
            dir
        };
        let mut native = Command::new(runner.bin());
        native
            .arg("--logfile")
            .arg(root.join(format!("{case}-convert-native.log")));
        let native_dir = run("native", native);
        let ares_dir = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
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
                "result report {case}"
            );
        }
    }
}
