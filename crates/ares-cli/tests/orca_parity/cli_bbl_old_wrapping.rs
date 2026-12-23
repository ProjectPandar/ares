//! `OrcaSlicer.cpp:1792,4287-4290`: a BBL-family 3MF whose file version is
//! older than 2.2.0, including a missing or unreadable one left at 0.0.0,
//! force-disables wrapping detection after presets and CLI overrides apply
//! (spec: docs/architecture/bbl-old-3mf-wrapping-disable.md).
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    case_support::{cli_inventory as inventory, cli_run as run},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const OLD: &[u8] = include_bytes!("../../../../tests/parity/validation/bbl-old-wrapping/old.3mf");
const NO_VERSION: &[u8] =
    include_bytes!("../../../../tests/parity/validation/bbl-old-wrapping/no-version.3mf");
const UNREADABLE_VERSION: &[u8] =
    include_bytes!("../../../../tests/parity/validation/bbl-old-wrapping/unreadable-version.3mf");
const NEW: &[u8] = include_bytes!("../../../../tests/parity/validation/bbl-old-wrapping/new.3mf");

#[test]
fn bbl_old_3mf_force_disables_wrapping_detection() {
    let outcome = compare("old", OLD, 0);
    assert!(
        outcome
            .gcode
            .lines()
            .any(|line| line == "; enable_wrapping_detection = 0"),
        "force-disabled wrapping detection missing from footer: {:?}",
        outcome.root
    );
}

#[test]
fn bbl_3mf_without_version_force_disables_wrapping_detection() {
    let outcome = compare("no-version", NO_VERSION, 0);
    assert!(
        outcome
            .gcode
            .lines()
            .any(|line| line == "; enable_wrapping_detection = 0"),
        "force-disabled wrapping detection missing from footer: {:?}",
        outcome.root
    );
}

#[test]
fn bbl_3mf_with_unreadable_version_force_disables_wrapping_detection() {
    let outcome = compare("unreadable-version", UNREADABLE_VERSION, 0);
    assert!(
        outcome
            .gcode
            .lines()
            .any(|line| line == "; enable_wrapping_detection = 0"),
        "force-disabled wrapping detection missing from footer: {:?}",
        outcome.root
    );
}

#[test]
fn bbl_new_3mf_keeps_wrapping_detection_rejection() {
    let outcome = compare("new", NEW, 192);
    assert!(
        outcome
            .stderr
            .contains("too close to the clumping detection area"),
        "unexpected rejection text: {:?}",
        outcome.root
    );
}

struct Outcome {
    root: PathBuf,
    stderr: String,
    gcode: String,
}

fn compare(name: &str, project: &[u8], expected_exit: i32) -> Outcome {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return Outcome {
            root: PathBuf::new(),
            stderr: String::new(),
            gcode: String::new(),
        };
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-bbl-old-wrapping-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--arrange",
        "0",
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        native.status.code(),
        Some(expected_exit),
        "native exit: {root:?}\n{}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    let expected: &[&str] = if expected_exit == 0 {
        &["out/", "out/plate_1.gcode", "out/result.json"]
    } else {
        &["out/", "out/result.json"]
    };
    assert_eq!(inventory(&native_cwd), expected, "{root:?}");
    assert_eq!(inventory(&ares_cwd), expected, "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&native_report) == result_comparison_bytes(&ares_report),
        "complete report differs: {root:?}"
    );
    let gcode_path = "out/plate_1.gcode";
    let gcode = if expected_exit == 0 {
        let native_gcode = fs::read(native_cwd.join(gcode_path)).unwrap();
        let ares_gcode = fs::read(ares_cwd.join(gcode_path)).unwrap();
        compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|difference| panic!("{difference}\n{root:?}"));
        String::from_utf8(ares_gcode).unwrap()
    } else {
        assert!(!native_cwd.join(gcode_path).exists(), "{root:?}");
        assert!(!ares_cwd.join(gcode_path).exists(), "{root:?}");
        String::new()
    };
    Outcome {
        root,
        stderr: String::from_utf8_lossy(&ares.stderr).into_owned(),
        gcode,
    }
}
