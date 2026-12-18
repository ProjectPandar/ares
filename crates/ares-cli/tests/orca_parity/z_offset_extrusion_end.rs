//! Extrusion endpoints emitted at Z=0 (`GCodeProcessor.cpp:5351-5365`) are
//! rewritten to the current toolpath height before the vertex is stored.
//! With `--z-offset -1`, first-layer extrusions emit `G1 Z0`; Native rewrites
//! those endpoints to the current height while Ares leaves them at zero,
//! shifting the timing of following z-hops and progress markers. Compare the
//! complete G-code with only the generator banner normalized, alongside a
//! `--z-offset 0` control that has no zero-Z extrusion endpoints.

use std::fs;
use std::process::Command;

use crate::golden;
use crate::runner::OrcaRunner;
use crate::runner::native_api_cli::{NativeCase, sha};

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/z-offset-extrusion-end/mk4-saved.3mf");
const PROJECT_SHA256: &str = "8dce50a4b99967b3e7fed0991b70e10eec1c8aeadb0c5350b4461a6e155693ed";

fn compare_whole_gcode(label: &str, z_offset: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(PROJECT), PROJECT_SHA256);
    let options = ["--z-offset", z_offset];
    let case = NativeCase::slice_live_with_args(
        &runner,
        PROJECT,
        &format!("z-offset-extrusion-end-{label}-"),
        &options,
    );
    let zero_z_lines = case.native.lines().filter(|line| *line == "G1 Z0").count();
    if z_offset == "-1" {
        assert!(zero_z_lines > 0, "{label}: Native has no G1 Z0 endpoint");
    } else {
        assert_eq!(zero_z_lines, 0, "{label}: control unexpectedly has G1 Z0");
    }
    assert!(
        case.native.lines().any(|line| line.starts_with("M73 ")),
        "{label}: Native has no progress markers"
    );

    let output_dir = case.root.join("ares");
    fs::create_dir(&output_dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&output_dir)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(case.root.join("ares.stderr"), &output.stderr).unwrap();
    assert!(output.status.success(), "{label}: Ares failed: {output:?}");
    golden::compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output_dir.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label}: {error}; artifacts at {:?}", case.root));
}

#[test]
fn negative_z_offset_zero_extrusion_end_matches_native_whole_gcode() {
    compare_whole_gcode("z-offset-minus-one", "-1");
}

#[test]
fn zero_z_offset_control_matches_native_whole_gcode() {
    compare_whole_gcode("z-offset-zero", "0");
}
