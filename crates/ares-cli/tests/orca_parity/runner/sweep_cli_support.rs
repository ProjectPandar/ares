#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use super::OrcaRunner;
use crate::{case_support::cli_run as run, golden, native_wall_clock::result_comparison_bytes};

pub(super) fn compare_cli(root: &Path, argv: &[OsString], runner: &OrcaRunner) {
    compare_cli_inner(root, argv, runner, true);
}

pub(super) fn compare_cli_keep_dev(root: &Path, argv: &[OsString], runner: &OrcaRunner) {
    compare_cli_inner(root, argv, runner, false);
}

fn compare_cli_inner(root: &Path, argv: &[OsString], runner: &OrcaRunner, strip_dev: bool) {
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for cwd in [&native_cwd, &ares_cwd] {
        assert!(
            cwd.join("out/plate_1.gcode").is_file(),
            "missing G-code in {cwd:?}"
        );
        assert!(
            cwd.join("out/result.json").is_file(),
            "missing report in {cwd:?}"
        );
    }
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result report differs at {root:?}"
    );
    let mut native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let mut ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    if strip_dev {
        native_gcode = without_dev_comment_lines(&native_gcode);
        ares_gcode = without_dev_comment_lines(&ares_gcode);
    }
    assert!(!native_gcode.is_empty(), "empty Native G-code at {root:?}");
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|difference| panic!("G-code differs at {root:?}: {difference}"));
}

fn without_dev_comment_lines(bytes: &[u8]) -> Vec<u8> {
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"; filament_dev_"))
        .flatten()
        .copied()
        .collect()
}
