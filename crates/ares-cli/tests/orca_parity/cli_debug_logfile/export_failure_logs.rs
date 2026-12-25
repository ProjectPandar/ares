//! Missing `--export-3mf` failure log lines for unmappable multi-extruder filaments (`rc=190`)
//! and empty plates after `Print::apply` (`rc=206`, `OrcaSlicer.cpp:6763,6885,7049`).

use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    runner::{OrcaRunner, repo_root},
};

const UNMAPPABLE_AUTO: &str = "nozzle-reader-clearance/left.3mf";
const NONPRINTABLE_INSIDE: &str = "partial-volume/nonprintable-inside.3mf";

#[test]
fn unmappable_auto_filament_export_logs_plate_error_like_native() {
    for slice in ["0", "1"] {
        compare(
            UNMAPPABLE_AUTO,
            &[
                "--slice",
                slice,
                "--outputdir",
                "out",
                "--export-3mf",
                "e.3mf",
            ],
            190,
            "plate 1 : some filaments can not be mapped under auto mode for multi extruder printer ",
        );
    }
}

#[test]
fn nonprintable_inside_export_logs_empty_after_apply_like_native() {
    for args in [
        &[
            "--slice",
            "0",
            "--outputdir",
            "out",
            "--export-3mf",
            "e.3mf",
        ][..],
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-3mf",
            "e.3mf",
        ],
        &["--slice", "0", "--outputdir", "out"],
    ] {
        compare(
            NONPRINTABLE_INSIDE,
            args,
            206,
            "plate 1: Nothing to be sliced, Either the print is empty or no object is fully inside the print volume after apply.",
        );
    }
}

fn compare(fixture: &str, flags: &[&str], exit: i32, expected_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("export-failure-logs-");
    let input = repo_root().join("tests/parity").join(fixture);
    let args = [flags, &[input.to_str().unwrap()]].concat();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        assert_eq!(
            invoke_cli(bin, cwd, &args),
            Some(exit),
            "{fixture} {flags:?}: {cwd:?}"
        );
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read_to_string(root.join("ares").join(channel)).unwrap(),
            fs::read_to_string(root.join("native").join(channel)).unwrap(),
            "{fixture} {flags:?}: {channel}"
        );
    }
    assert_eq!(
        inventory(&ares),
        inventory(&native),
        "{fixture} {flags:?}: files"
    );
    let native_log = fs::read_to_string(native.join("00000.log")).unwrap();
    let ares_log = fs::read_to_string(ares.join("00000.log")).unwrap_or_default();
    assert!(
        native_log.contains(expected_line),
        "{fixture} {flags:?}: native log {native_log:?}"
    );
    assert_eq!(ares_log, native_log, "{fixture} {flags:?}: 00000.log");
}
