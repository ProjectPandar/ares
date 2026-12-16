use std::{fs, path::Path};

use super::{OrcaRunner, stock::*};
use crate::{
    case_support::cli_no_check::{gcode, inventory, run},
    native_wall_clock::result_comparison_bytes,
};

const CUBES: [&str; 2] = ["cube10.stl", "stock-rectilinear/cube20.stl"];
const ASYMMETRIC: [&str; 2] = [
    "direct-stl-allow-rotations/notched-90.stl",
    "arachne/neck.stl",
];

fn refusal(models: &[&str], options: &[&str], advice: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let argv = slice_args(KOBRA_3, models, options);
    let native = compare_refusal(&runner, &argv, -50);
    if advice {
        assert!(native.stderr.starts_with(
            b"plate 1: No object is fully inside the print volume. Arrange ran without rotations."
        ));
    } else {
        assert!(native.stderr.is_empty());
    }
    let log = compare_log(&runner, Some("00000.log"));
    assert!(log.starts_with(b"plate 1: Nothing to be sliced"));
}

#[test]
fn default_arrangement_advises_rotation() {
    refusal(&CUBES, &[], true);
}

#[test]
fn reversed_inputs_keep_the_advice() {
    refusal(&[CUBES[1], CUBES[0]], &[], true);
}

#[test]
fn explicitly_disabled_rotation_keeps_the_advice() {
    refusal(&CUBES, &["--allow-rotations=0"], true);
}

#[test]
fn enabled_rotation_keeps_the_default_reason_when_neither_part_fits() {
    refusal(&CUBES, &["--allow-rotations"], false);
}

#[test]
fn skipping_arrangement_gives_no_advice() {
    refusal(&CUBES, &["--arrange", "0"], false);
}

#[test]
fn rotation_permission_alone_preserves_the_partial_volume_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let argv = slice_args(MK4, &ASYMMETRIC, &["--arrange", "0", "--allow-rotations"]);
    compare_refusal(&runner, &argv, -52);
    compare_log(&runner, Some("00000.log"));
}

fn success(profiles: [&str; 3], options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = slice_args(profiles, &ASYMMETRIC, options);
    let native = run(runner.bin(), root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert!(native.status.success(), "{root:?} {native:?}");
    assert!(ares.status.success(), "{root:?} {ares:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let outputs = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        assert_eq!(
            inventory(&cwd),
            ["out/", "out/plate_1.gcode", "out/result.json"],
            "{cwd:?}"
        );
        let report = fs::read(cwd.join("out/result.json")).unwrap();
        (result_comparison_bytes(&report), gcode(&cwd))
    };
    let (report, path) = outputs("native");
    let (actual, actual_path) = outputs("ares");
    assert_eq!(actual, report, "{root:?}");
    assert!(actual_path == path, "G-code differs at {root:?}");
}

#[test]
fn mk4_uses_rotated_placement() {
    success(MK4, &["--allow-rotations"]);
}

#[test]
fn x1_carbon_uses_rotated_placement() {
    success(X1_CARBON, &["--allow-rotations"]);
}

#[test]
fn mk4_keeps_default_placement() {
    success(MK4, &[]);
}
