//! OrcaSlicer 2.5.0 `GCode.cpp:8557-8579,8696-8731` and
//! `ExtrusionEntity.cpp:445-481,530-618`: a zero scarf minimum
//! length still takes the sloped-loop branch, which trims the
//! seam ends and emits the trimmed paths flat.

use std::{fs, process::Command};

use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    runner::native_api_cli::{NativeCase, sha},
};

const MK4_PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const MK4_PROJECT_SHA256: &str = "95dca79f8de403d14ccb1ce9230776cd5f33c8dfa2a859a4d5091ca222ad98fe";

#[test]
fn seam_slope_zero_min_length_all_matches_native() {
    compare(
        "all-zero",
        &["--seam-slope-type=all", "--seam-slope-min-length=0"],
    );
}

#[test]
fn seam_slope_zero_min_length_external_matches_native() {
    compare(
        "external-zero",
        &["--seam-slope-type=external", "--seam-slope-min-length=0"],
    );
}

#[test]
fn seam_slope_entire_loop_zero_min_length_matches_native() {
    compare(
        "entire-zero",
        &[
            "--seam-slope-type=all",
            "--seam-slope-entire-loop=1",
            "--seam-slope-min-length=0",
        ],
    );
}

#[test]
fn seam_slope_positive_min_length_control_matches_native() {
    compare(
        "all-positive",
        &["--seam-slope-type=all", "--seam-slope-min-length=1"],
    );
}

fn compare(label: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(MK4_PROJECT), MK4_PROJECT_SHA256);
    let case = NativeCase::slice_live_with_args(
        &runner,
        MK4_PROJECT,
        &format!("scarf-minlen-{label}-"),
        options,
    );
    let output_dir = case.root.join("ares-out");
    fs::create_dir(&output_dir).unwrap();
    let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
        .arg("--slice")
        .arg("1")
        .arg("--outputdir")
        .arg(&output_dir)
        .args(options.iter().copied())
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {:?}: {cli:?}", case.root);
    compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output_dir.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}
